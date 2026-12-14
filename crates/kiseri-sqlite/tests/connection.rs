//! The single connection: waiting for it, the timeout, and what frees it.

#![cfg(feature = "driver")]

mod common;

use std::time::{Duration, Instant};

use kiseri::driver::Driver;
use kiseri::{Error, Kiseri};
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

use common::{block_on, raw, run, seeded};

#[test]
fn a_second_caller_times_out_with_connection_busy() {
    let driver = SqliteDriver::in_memory()
        .unwrap()
        .acquire_timeout(Duration::from_millis(150));
    block_on(run(&driver, common::SCHEMA)).unwrap();
    let db = Kiseri::new(SqliteDialect::new(driver.clone()));

    let held = block_on(driver.acquire_connection()).unwrap();
    let started = Instant::now();
    let error = block_on(db.select_from("wizard").select_all().execute()).unwrap_err();
    let waited = started.elapsed();
    assert!(matches!(error, Error::ConnectionBusy), "{error:?}");
    assert!(waited >= Duration::from_millis(150), "gave up after {waited:?}");
    assert!(waited < Duration::from_secs(2), "waited {waited:?}");

    // Releasing the first connection makes the next acquire succeed.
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
fn a_zero_timeout_fails_at_once_when_busy() {
    let driver = SqliteDriver::in_memory().unwrap().acquire_timeout(Duration::ZERO);
    let _held = block_on(driver.acquire_connection()).unwrap();
    let started = Instant::now();
    assert!(matches!(block_on(driver.acquire_connection()), Err(Error::ConnectionBusy)));
    assert!(started.elapsed() < Duration::from_millis(500));
}

#[test]
fn the_largest_timeout_does_not_overflow() {
    let driver = SqliteDriver::in_memory().unwrap().acquire_timeout(Duration::MAX);
    let held = block_on(driver.acquire_connection()).unwrap();
    // A waiter registers against the far deadline without panicking in its timer.
    let contender = driver.clone();
    let waiter = std::thread::spawn(move || block_on(contender.acquire_connection()).map(drop));
    std::thread::sleep(Duration::from_millis(100));
    drop(held);
    waiter.join().unwrap().unwrap();
}

#[test]
fn a_dropped_acquire_future_leaves_the_connection_free() {
    let driver = SqliteDriver::in_memory()
        .unwrap()
        .acquire_timeout(Duration::from_secs(30));
    let held = block_on(driver.acquire_connection()).unwrap();
    {
        // Poll once so the waiter registers and starts its timer, then drop it.
        use std::task::{Context, Waker};
        let mut waiting = driver.acquire_connection();
        let polled = waiting.as_mut().poll(&mut Context::from_waker(Waker::noop()));
        assert!(polled.is_pending());
    }
    drop(held);
    assert!(block_on(driver.acquire_connection()).is_ok());
}

#[test]
fn a_connection_dropped_mid_query_frees_the_connection() {
    let (driver, _db) = seeded();
    let mut connection = block_on(driver.acquire_connection()).unwrap();
    let query = raw("select count(*) from wizard");
    {
        // The future is dropped before its first poll; the connection value is what holds the slot.
        let _unpolled = connection.execute_query(&query);
    }
    drop(connection);
    let again = block_on(driver.acquire_connection()).unwrap();
    drop(again);
}

#[test]
fn queries_run_in_order_on_the_worker() {
    let (_driver, db) = seeded();
    for round in 0..50 {
        let row = block_on(
            db.insert_into("spell")
                .values([("name", format!("Charm {round}").into())])
                .returning(["id"])
                .execute_take_first_or_throw(),
        )
        .unwrap();
        assert_eq!(row.get::<i64>("id").unwrap(), 4 + round);
    }
}

#[test]
fn a_file_database_persists_across_drivers() {
    let dir = std::env::temp_dir().join(format!("kiseri-sqlite-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("hogwarts.db");
    {
        let driver = SqliteDriver::open(&path).unwrap();
        block_on(run(
            &driver,
            &["create table owl (name text)", "insert into owl values ('Hedwig')"],
        ))
        .unwrap();
    }
    let db = Kiseri::new(SqliteDialect::new(SqliteDriver::open(&path).unwrap()));
    let rows = block_on(db.select_from("owl").select_all().execute()).unwrap();
    assert_eq!(rows[0].get::<String>("name").unwrap(), "Hedwig");
    std::fs::remove_dir_all(&dir).unwrap();
}
