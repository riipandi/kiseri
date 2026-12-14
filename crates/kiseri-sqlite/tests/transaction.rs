//! Transactions, savepoints, pinned connections, streams through `Kiseri`, and cancellation, on an
//! in-memory SQLite database.

#![cfg(feature = "driver")]

mod common;

use std::future::{Future, poll_fn};
use std::pin::{Pin, pin};
use std::task::{Context, Waker};
use std::thread;
use std::time::{Duration, Instant};

use futures_core::Stream;
use kiseri::{AccessMode, CancelStrategy, Error, FromRow, IsolationLevel, Kiseri, Result, Row, sql};
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

use common::{SCHEMA, block_on, run, seeded};

#[derive(Debug, PartialEq, FromRow)]
struct Spell {
    name: String,
}

/// A scalar subquery that counts an endless series: it runs until it is interrupted.
const ENDLESS: &str = "(with recursive c(x) as (select 1 union all select x + 1 from c) select count(*) from c)";

fn count(db: &Kiseri, table: &str) -> usize {
    block_on(db.select_from(table).select("id").execute()).unwrap().len()
}

fn poll_once<F: Future>(future: Pin<&mut F>) -> bool {
    future.poll(&mut Context::from_waker(Waker::noop())).is_ready()
}

fn spell(name: &str) -> Vec<(&'static str, kiseri::Value)> {
    vec![("name", name.into())]
}

#[test]
fn a_transaction_commits_on_ok_and_returns_the_value() {
    let (_driver, db) = seeded();
    let id = block_on(db.transaction(async |trx| {
        let row = trx
            .insert_into("spell")
            .values(spell("Lumos"))
            .returning("id")
            .execute_take_first_or_throw()
            .await?;
        trx.insert_into("spell").values(spell("Nox")).execute().await?;
        row.get::<i64>("id")
    }))
    .unwrap();
    assert_eq!(id, 4);
    assert_eq!(count(&db, "spell"), 5);
}

#[test]
fn a_transaction_rolls_back_on_err_and_returns_the_error() {
    let (_driver, db) = seeded();
    let result = block_on(db.transaction(async |trx| {
        trx.insert_into("spell").values(spell("Lumos")).execute().await?;
        // The second insert breaks the unique name.
        trx.insert_into("spell").values(spell("Lumos")).execute().await?;
        Ok::<_, Error>(())
    }));
    assert!(matches!(result, Err(Error::Database(_))));
    assert_eq!(count(&db, "spell"), 3);
}

#[test]
fn a_user_error_rolls_back_too() {
    #[derive(Debug)]
    enum SpellError {
        Database,
        Forbidden,
    }
    impl From<Error> for SpellError {
        fn from(_: Error) -> Self {
            Self::Database
        }
    }
    let (_driver, db) = seeded();
    let result = block_on(db.transaction(async |trx| {
        trx.insert_into("spell").values(spell("Crucio")).execute().await?;
        Err::<(), _>(SpellError::Forbidden)
    }));
    assert!(matches!(result, Err(SpellError::Forbidden)));
    assert_eq!(count(&db, "spell"), 3);
}

#[test]
fn nested_savepoints_roll_back_to_the_right_point() {
    let (_driver, db) = seeded();
    block_on(async {
        let trx = db.start_transaction().execute().await?;
        trx.insert_into("spell").values(spell("Lumos")).execute().await?;
        trx.savepoint("one").await?;
        trx.insert_into("spell").values(spell("Nox")).execute().await?;
        trx.savepoint("two").await?;
        trx.insert_into("spell").values(spell("Accio")).execute().await?;
        assert_eq!(count_in(&trx).await, 6);

        trx.rollback_to_savepoint("two").await?;
        assert_eq!(count_in(&trx).await, 5);
        trx.release_savepoint("two").await?;

        trx.rollback_to_savepoint("one").await?;
        assert_eq!(count_in(&trx).await, 4);
        trx.commit().await
    })
    .unwrap();
    assert_eq!(count(&db, "spell"), 4);
    let names: Vec<String> = block_on(db.select_from("spell").select("name").execute())
        .unwrap()
        .iter()
        .map(|row| row.get("name").unwrap())
        .collect();
    assert!(names.contains(&"Lumos".to_owned()) && !names.contains(&"Nox".to_owned()));
}

async fn count_in(trx: &kiseri::ControlledTransaction) -> usize {
    trx.select_from("spell").select("id").execute().await.unwrap().len()
}

#[test]
fn a_savepoint_name_cannot_carry_sql() {
    let (_driver, db) = seeded();
    block_on(async {
        let trx = db.start_transaction().execute().await?;
        trx.savepoint(r#"x"; drop table spell; --"#).await?;
        trx.release_savepoint(r#"x"; drop table spell; --"#).await?;
        trx.commit().await
    })
    .unwrap();
    assert_eq!(count(&db, "spell"), 3);
}

#[test]
fn settings_are_ignored_on_sqlite() {
    let (_driver, db) = seeded();
    block_on(async {
        let trx = db
            .start_transaction()
            .set_isolation_level(IsolationLevel::Serializable)
            .set_access_mode(AccessMode::ReadOnly)
            .execute()
            .await?;
        // A read-only transaction would refuse this on Postgres.
        trx.insert_into("spell").values(spell("Lumos")).execute().await?;
        trx.commit().await
    })
    .unwrap();
    assert_eq!(count(&db, "spell"), 4);
}

#[test]
fn a_dropped_uncommitted_transaction_is_rolled_back_before_the_next_use() {
    let (_driver, db) = seeded();
    let trx = block_on(db.start_transaction().execute()).unwrap();
    block_on(trx.insert_into("spell").values(spell("Lumos")).execute()).unwrap();
    drop(trx);
    // The outer `db` takes the connection right away; the queued rollback runs first.
    assert_eq!(count(&db, "spell"), 3);
    block_on(db.insert_into("spell").values(spell("Nox")).execute()).unwrap();
    assert_eq!(count(&db, "spell"), 4);
}

#[test]
fn a_dropped_transaction_future_is_rolled_back() {
    let (_driver, db) = seeded();
    {
        let future = db.transaction(async |trx| {
            trx.insert_into("spell").values(spell("Lumos")).execute().await?;
            std::future::pending::<()>().await;
            Ok::<_, Error>(())
        });
        let mut future = pin!(future);
        for _ in 0..50 {
            assert!(!poll_once(future.as_mut()));
            thread::sleep(Duration::from_millis(2));
        }
    }
    assert_eq!(count(&db, "spell"), 3);
}

#[test]
fn a_committed_transaction_refuses_more_use() {
    let (_driver, db) = seeded();
    let trx = block_on(db.start_transaction().execute()).unwrap();
    block_on(trx.insert_into("spell").values(spell("Lumos")).execute()).unwrap();
    block_on(trx.commit()).unwrap();
    assert!(trx.is_committed() && !trx.is_rolled_back());
    assert!(matches!(
        block_on(trx.select_from("spell").select_all().execute()),
        Err(Error::TransactionCommitted)
    ));
    assert!(matches!(block_on(trx.commit()), Err(Error::TransactionCommitted)));
    assert!(matches!(block_on(trx.rollback()), Err(Error::TransactionCommitted)));
    assert_eq!(count(&db, "spell"), 4);
}

#[test]
fn a_rolled_back_transaction_refuses_more_use() {
    let (_driver, db) = seeded();
    let trx = block_on(db.start_transaction().execute()).unwrap();
    block_on(trx.insert_into("spell").values(spell("Lumos")).execute()).unwrap();
    block_on(trx.rollback()).unwrap();
    assert!(trx.is_rolled_back() && !trx.is_committed());
    assert!(matches!(
        block_on(trx.select_from("spell").select_all().execute()),
        Err(Error::TransactionAborted)
    ));
    assert!(matches!(block_on(trx.savepoint("s")), Err(Error::TransactionAborted)));
    assert_eq!(count(&db, "spell"), 3);
}

#[test]
fn a_transaction_that_sqlite_ends_on_its_own_is_aborted() {
    let (driver, db) = seeded();
    block_on(run(&driver, &["create table owl (name text primary key on conflict rollback)"])).unwrap();
    block_on(db.insert_into("owl").values(spell_owl("Hedwig")).execute()).unwrap();

    let trx = block_on(db.start_transaction().execute()).unwrap();
    block_on(trx.insert_into("spell").values(spell("Lumos")).execute()).unwrap();
    // `on conflict rollback` makes SQLite end the whole transaction.
    let failed = block_on(trx.insert_into("owl").values(spell_owl("Hedwig")).execute());
    assert!(matches!(failed, Err(Error::Database(_))), "the database's own error comes back");
    assert!(trx.is_rolled_back());
    assert!(matches!(
        block_on(trx.select_from("spell").select_all().execute()),
        Err(Error::TransactionAborted)
    ));
    assert!(matches!(block_on(trx.commit()), Err(Error::TransactionAborted)));
    assert_eq!(count(&db, "spell"), 3, "the first insert went with the transaction");
}

#[test]
fn a_commit_after_sqlite_ended_the_transaction_returns_aborted() {
    let (driver, db) = seeded();
    block_on(run(&driver, &["create table owl (name text primary key on conflict rollback)"])).unwrap();
    block_on(db.insert_into("owl").values(spell_owl("Hedwig")).execute()).unwrap();
    let result = block_on(db.transaction(async |trx| {
        // The closure swallows the error that ended the transaction.
        let _ = trx.insert_into("owl").values(spell_owl("Hedwig")).execute().await;
        Ok::<_, Error>(())
    }));
    assert!(matches!(result, Err(Error::TransactionAborted)));
}

fn spell_owl(name: &str) -> Vec<(&'static str, kiseri::Value)> {
    spell(name)
}

#[test]
fn the_outer_db_inside_a_transaction_returns_connection_busy() {
    let driver = SqliteDriver::in_memory()
        .unwrap()
        .acquire_timeout(Duration::from_millis(150));
    block_on(run(&driver, SCHEMA)).unwrap();
    let db = Kiseri::new(SqliteDialect::new(driver));
    let started = Instant::now();
    let outcome = block_on(db.transaction(async |trx| {
        trx.insert_into("spell").values(spell("Lumos")).execute().await?;
        // Kysely hangs here; the single connection is held by the transaction.
        let outer = db.select_from("spell").select_all().execute().await;
        Ok::<_, Error>(outer)
    }))
    .unwrap();
    assert!(matches!(outcome, Err(Error::ConnectionBusy)));
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(count(&db, "spell"), 4, "the transaction itself still committed");
}

#[test]
fn a_connection_block_pins_the_connection() {
    let driver = SqliteDriver::in_memory()
        .unwrap()
        .acquire_timeout(Duration::from_millis(150));
    block_on(run(&driver, SCHEMA)).unwrap();
    let db = Kiseri::new(SqliteDialect::new(driver));
    let (inside, outside) = block_on(db.connection(async |conn| {
        let first = conn.select_from("spell").select_all().execute().await?;
        let second = conn.select_from("house").select_all().execute().await?;
        let outer = db.select_from("spell").select_all().execute().await;
        Ok::<_, Error>(((first.len(), second.len()), outer))
    }))
    .unwrap();
    assert_eq!(inside, (3, 4));
    assert!(matches!(outside, Err(Error::ConnectionBusy)));
    // The connection went back when the block ended.
    assert_eq!(count(&db, "spell"), 3);
}

#[test]
fn stream_yields_every_row_one_at_a_time() {
    let (driver, db) = seeded();
    block_on(run(
        &driver,
        &["insert into spell (name)
            with recursive n(i) as (select 1 union all select i + 1 from n where i < 1000)
            select 'Charm ' || i from n"],
    ))
    .unwrap();
    let rows = collect(Box::pin(db.select_from("spell").select_all().stream(100)));
    assert_eq!(rows.len(), 1003);
    assert!(rows.iter().all(Result::is_ok));
    // The connection went back: another query runs at once.
    assert_eq!(count(&db, "spell"), 1003);
}

#[test]
fn stream_as_decodes_into_a_struct() {
    let (_driver, db) = seeded();
    let spells = collect_as(Box::pin(
        db.select_from("spell")
            .select(["name"])
            .order_by("id")
            .stream_as::<Spell>(2),
    ));
    let names: Vec<_> = spells.into_iter().map(|spell| spell.unwrap().name).collect();
    assert_eq!(names, ["Patronus Charm", "Disarming Charm", "Killing Curse"]);
}

#[test]
fn a_stream_inside_a_transaction_sees_its_uncommitted_rows() {
    let (_driver, db) = seeded();
    let seen = block_on(db.transaction(async |trx| {
        trx.insert_into("spell").values(spell("Lumos")).execute().await?;
        let mut stream = Box::pin(trx.select_from("spell").select(["name"]).stream(2));
        let mut seen = 0;
        while let Some(row) = poll_fn(|cx| stream.as_mut().poll_next(cx)).await {
            row?;
            seen += 1;
        }
        Ok::<_, Error>(seen)
    }))
    .unwrap();
    assert_eq!(seen, 4);
}

#[test]
fn a_dropped_stream_frees_the_connection() {
    let (_driver, db) = seeded();
    {
        let mut stream = Box::pin(db.select_from("spell").select_all().stream(1));
        let first = block_on(poll_fn(|cx| stream.as_mut().poll_next(cx)));
        assert!(matches!(first, Some(Ok(_))));
    }
    assert_eq!(count(&db, "spell"), 3);
}

fn collect(mut stream: Pin<Box<impl Stream<Item = Result<Row>>>>) -> Vec<Result<Row>> {
    let mut items = Vec::new();
    while let Some(item) = block_on(poll_fn(|cx| stream.as_mut().poll_next(cx))) {
        items.push(item);
    }
    items
}

fn collect_as<T>(mut stream: Pin<Box<impl Stream<Item = Result<T>>>>) -> Vec<Result<T>> {
    let mut items = Vec::new();
    while let Some(item) = block_on(poll_fn(|cx| stream.as_mut().poll_next(cx))) {
        items.push(item);
    }
    items
}

/// Drops an endless query after it has started, then times how long the connection takes to
/// become usable.
fn drop_endless_query_then_wait(db: &Kiseri, strategy: Option<CancelStrategy>) -> Duration {
    let mut query = db
        .select_from("house")
        .select("id")
        .where_("id", ">", sql::raw(ENDLESS));
    if let Some(strategy) = strategy {
        query = query.cancel_strategy(strategy);
    }
    {
        let future = query.execute();
        let mut future = pin!(future);
        assert!(!poll_once(future.as_mut()));
        // Let the worker start the statement.
        thread::sleep(Duration::from_millis(50));
        assert!(!poll_once(future.as_mut()));
    }
    let started = Instant::now();
    assert_eq!(count(db, "spell"), 3);
    started.elapsed()
}

#[test]
fn a_dropped_long_query_is_interrupted() {
    for strategy in [
        None,
        Some(CancelStrategy::CancelQuery),
        Some(CancelStrategy::KillSession),
    ] {
        let (_driver, db) = seeded();
        let waited = drop_endless_query_then_wait(&db, strategy);
        assert!(waited < Duration::from_secs(2), "{strategy:?}: waited {waited:?}");
    }
}

#[test]
fn a_dropped_long_stream_is_interrupted() {
    let (_driver, db) = seeded();
    // The endless series yields no row, so the worker never reaches the channel; only the
    // interrupt ends it.
    let mut stream = Box::pin(
        db.select_from("house")
            .select("id")
            .where_("id", ">", sql::raw(ENDLESS))
            .stream(10),
    );
    assert!(poll_once(
        pin!(poll_fn(|cx| {
            let _ = stream.as_mut().poll_next(cx);
            std::task::Poll::Ready(())
        }))
        .as_mut()
    ));
    thread::sleep(Duration::from_millis(50));
    drop(stream);
    let started = Instant::now();
    assert_eq!(count(&db, "spell"), 3);
    assert!(started.elapsed() < Duration::from_secs(2));
}

/// A finite scalar subquery that keeps the worker busy for a moment.
const SLOW: &str =
    "(with recursive c(x) as (select 1 union all select x + 1 from c where x < 4000000) select count(*) from c)";

#[test]
fn ignore_query_lets_the_statement_finish() {
    let (_driver, db) = seeded();
    let update = db
        .update_table("spell")
        .set("incantation", "Done")
        .where_("id", "<", sql::raw(SLOW))
        .cancel_strategy(CancelStrategy::IgnoreQuery);
    {
        let future = update.execute();
        let mut future = pin!(future);
        assert!(!poll_once(future.as_mut()));
        thread::sleep(Duration::from_millis(30));
        assert!(!poll_once(future.as_mut()));
    }
    // The next caller queues behind the statement, which ran to the end and committed.
    let done = block_on(
        db.select_from("spell")
            .select("id")
            .where_("incantation", "=", "Done")
            .execute(),
    )
    .unwrap();
    assert_eq!(done.len(), 3);
}
