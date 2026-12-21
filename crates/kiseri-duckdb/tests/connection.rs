//! The single connection: waiting for it, the timeout, cancelling a statement, files, and the
//! session settings.

#![cfg(feature = "driver")]

mod common;

use std::future::Future;
use std::task::{Context, Waker};
use std::time::{Duration, Instant};

use kiseri::driver::{CancelStrategy, Driver};
use kiseri::{Error, Kiseri, sql};
use kiseri_duckdb::{DuckdbDialect, DuckdbDriver};

use common::{block_on, run, seeded};

/// A statement that runs for minutes unless it is interrupted.
const ENDLESS: &str = "select count(*) from range(1000000000) a, range(1000000000) b";

#[test]
fn a_second_caller_times_out_with_connection_busy() {
    let driver = DuckdbDriver::open_in_memory()
        .unwrap()
        .acquire_timeout(Duration::from_millis(150));
    block_on(run(&driver, common::SCHEMA)).unwrap();
    let db = Kiseri::new(DuckdbDialect::new(driver.clone()));

    let held = block_on(driver.acquire_connection()).unwrap();
    let started = Instant::now();
    let error = block_on(db.select_from("wizard").select_all().execute()).unwrap_err();
    let waited = started.elapsed();
    assert!(matches!(error, Error::ConnectionBusy), "{error:?}");
    assert!(waited >= Duration::from_millis(150), "gave up after {waited:?}");
    assert!(waited < Duration::from_secs(2), "waited {waited:?}");

    block_on(driver.release_connection(held)).unwrap();
    assert_eq!(block_on(db.select_from("wizard").select_all().execute()).unwrap().len(), 6);
}

#[test]
fn a_waiter_gets_the_connection_when_it_is_released() {
    let (driver, db) = seeded();
    let held = block_on(driver.acquire_connection()).unwrap();
    let waiter = std::thread::spawn(move || block_on(db.select_from("house").select_all().execute()));
    std::thread::sleep(Duration::from_millis(100));
    drop(held);
    assert_eq!(waiter.join().unwrap().unwrap().len(), 4);
}

#[test]
fn the_largest_timeout_does_not_overflow() {
    let driver = DuckdbDriver::open_in_memory().unwrap().acquire_timeout(Duration::MAX);
    let held = block_on(driver.acquire_connection()).unwrap();
    let contender = driver.clone();
    let waiter = std::thread::spawn(move || block_on(contender.acquire_connection()).map(drop));
    std::thread::sleep(Duration::from_millis(100));
    drop(held);
    waiter.join().unwrap().unwrap();
}

#[test]
fn a_dropped_query_is_interrupted_and_frees_the_connection() {
    let (driver, db) = seeded();
    let started = Instant::now();
    {
        let endless = sql::raw(ENDLESS);
        let mut running = std::pin::pin!(endless.execute(&db));
        // One poll sends the statement to the worker; dropping the future then cancels it.
        assert!(
            running
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop()))
                .is_pending()
        );
        std::thread::sleep(Duration::from_millis(200));
    }
    // The next statement waits for the connection, which is free once the interrupt landed.
    let rows = block_on(sql::raw("select 1 as one").execute(&db)).unwrap();
    assert_eq!(rows[0].get::<i64>("one").unwrap(), 1);
    assert!(started.elapsed() < Duration::from_secs(4), "took {:?}", started.elapsed());
    drop(driver);
}

#[test]
fn a_cancelled_statement_inside_a_transaction_aborts_it() {
    let (_driver, db) = seeded();
    let trx = block_on(db.start_transaction().execute()).unwrap();
    {
        let endless = sql::raw(ENDLESS);
        let mut running = std::pin::pin!(endless.execute(&trx));
        assert!(
            running
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop()))
                .is_pending()
        );
        std::thread::sleep(Duration::from_millis(200));
    }
    let error = block_on(trx.select_from("spell").select_all().execute()).unwrap_err();
    assert!(matches!(error, Error::TransactionAborted | Error::Cancelled), "{error:?}");
    assert!(matches!(block_on(trx.commit()), Err(Error::TransactionAborted)));
}

#[test]
fn ignore_query_lets_the_statement_finish() {
    let (driver, _) = seeded();
    let db = Kiseri::new(DuckdbDialect::new(driver).cancel_strategy(CancelStrategy::IgnoreQuery));
    {
        let slow = sql::raw("select count(*) from range(30000000) a, range(30) b");
        let mut running = std::pin::pin!(slow.execute(&db));
        assert!(
            running
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop()))
                .is_pending()
        );
    }
    // The statement is not interrupted, so the next caller waits behind it and then succeeds.
    let rows = block_on(sql::raw("select 2 as two").execute(&db)).unwrap();
    assert_eq!(rows[0].get::<i64>("two").unwrap(), 2);
}

#[test]
fn a_file_database_persists_across_drivers_and_a_second_open_is_refused() {
    let dir = std::env::temp_dir().join(format!("kiseri-duckdb-file-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("hogwarts.duckdb");
    {
        let driver = DuckdbDriver::open(&path).unwrap();
        assert!(DuckdbDriver::open(&path).is_err(), "one process opens a file once");
        block_on(run(
            &driver,
            &["create table owl (name varchar)", "insert into owl values ('Hedwig')"],
        ))
        .unwrap();
    }
    // The worker closes the file a moment after the last handle drops.
    let deadline = Instant::now() + Duration::from_secs(5);
    let driver = loop {
        match DuckdbDriver::open(&path) {
            Ok(driver) => break driver,
            Err(error) if Instant::now() > deadline => panic!("{error}"),
            Err(_) => std::thread::sleep(Duration::from_millis(10)),
        }
    };
    let db = Kiseri::new(DuckdbDialect::new(driver));
    let rows = block_on(db.select_from("owl").select_all().execute()).unwrap();
    assert_eq!(rows[0].get::<String>("name").unwrap(), "Hedwig");
    drop(db);
    std::thread::sleep(Duration::from_millis(100));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_read_only_database_refuses_a_write_and_reads() {
    let dir = std::env::temp_dir().join(format!("kiseri-duckdb-readonly-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("hogwarts.duckdb");
    {
        let driver = DuckdbDriver::open(&path).unwrap();
        block_on(run(
            &driver,
            &["create table owl (name varchar)", "insert into owl values ('Hedwig')"],
        ))
        .unwrap();
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    let driver = loop {
        match DuckdbDriver::builder(&path).read_only(true).build() {
            Ok(driver) => break driver,
            Err(error) if Instant::now() > deadline => panic!("{error}"),
            Err(_) => std::thread::sleep(Duration::from_millis(10)),
        }
    };
    let db = Kiseri::new(DuckdbDialect::new(driver));
    assert_eq!(block_on(db.select_from("owl").select_all().execute()).unwrap().len(), 1);
    let error = block_on(sql::raw("insert into owl values ('Errol')").execute(&db)).unwrap_err();
    assert!(error.to_string().contains("read-only"), "{error}");
    drop(db);
    std::thread::sleep(Duration::from_millis(100));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn extension_autoinstall_and_autoload_are_off() {
    let (_driver, db) = seeded();
    let rows = block_on(
        sql::raw(
            "select name, value from duckdb_settings()
             where name in ('autoinstall_known_extensions', 'autoload_known_extensions')",
        )
        .execute(&db),
    )
    .unwrap();
    assert_eq!(rows.len(), 2);
    for row in rows {
        assert_eq!(
            row.get::<String>("value").unwrap(),
            "false",
            "{}",
            row.get::<String>("name").unwrap()
        );
    }
}

#[test]
fn the_builder_applies_threads_and_a_memory_limit() {
    let driver = DuckdbDriver::builder(":memory:")
        .threads(2)
        .max_memory("256MB")
        .build()
        .unwrap();
    let db = Kiseri::new(DuckdbDialect::new(driver));
    let rows = block_on(
        sql::raw("select current_setting('threads') as threads, current_setting('memory_limit') as memory")
            .execute(&db),
    )
    .unwrap();
    assert_eq!(rows[0].get::<i64>("threads").unwrap(), 2);
    let memory = rows[0].get::<String>("memory").unwrap();
    assert!(memory.contains("244") || memory.contains("256"), "{memory}");
}
