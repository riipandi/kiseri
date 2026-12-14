//! A transaction SQLite ends on its own, streams through `Kiseri`, and cancellation, on an in-memory
//! SQLite database.

#![cfg(feature = "driver")]

mod common;

use std::future::{Future, poll_fn};
use std::pin::{Pin, pin};
use std::task::{Context, Waker};
use std::thread;
use std::time::{Duration, Instant};

use futures_core::Stream;
use kiseri::{CancelStrategy, Error, FromRow, Kiseri, Result, Row, sql};

use common::{block_on, run, seeded};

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
