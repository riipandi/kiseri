//! Streams, and queries dropped while they run.

#![allow(missing_docs)]

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::task::Poll;
use std::time::{Duration, Instant};

use futures_core::Stream;
use kiseri::driver::{CancelStrategy, TransactionSettings};
use kiseri::sql;
use kiseri::{Error, FromRow, Kiseri, QueryCreator, Result, Value};

use crate::Fixture;

/// Adds `total` spells named `Charm 1` and so on, after the three of the seed.
async fn fill_spells(db: &Kiseri, total: usize) {
    let rows: Vec<_> = (1..=total)
        .map(|i| [("name", Value::from(format!("Charm {i}")))])
        .collect();
    db.insert_into("spell").values(rows).execute_result().await.unwrap();
}

async fn collect<T>(stream: impl Stream<Item = Result<T>>) -> Vec<Result<T>> {
    let mut stream = pin!(stream);
    let mut items = Vec::new();
    while let Some(item) = poll_fn(|cx| stream.as_mut().poll_next(cx)).await {
        items.push(item);
    }
    items
}

async fn count(db: &QueryCreator, table: &str) -> usize {
    db.select_from(table).select("id").execute().await.unwrap().len()
}

pub async fn stream_yields_every_row_one_at_a_time(f: &Fixture) {
    fill_spells(&f.db, 1000).await;
    let rows = collect(f.db.select_from("spell").select_all().stream(100)).await;
    assert_eq!(rows.len(), 1003);
    assert!(rows.iter().all(Result::is_ok));
    // The connection went back: another query runs at once.
    assert_eq!(count(&f.db, "spell").await, 1003);
}

#[derive(Debug, PartialEq, FromRow)]
struct Spell {
    name: String,
}

pub async fn stream_as_decodes_into_a_struct(f: &Fixture) {
    let spells = collect(
        f.db.select_from("spell")
            .select(["name"])
            .order_by("id")
            .stream_as::<Spell>(2),
    )
    .await;
    let names: Vec<_> = spells.into_iter().map(|spell| spell.unwrap().name).collect();
    assert_eq!(names, ["Patronus Charm", "Disarming Charm", "Killing Curse"]);
}

pub async fn ten_thousand_rows_arrive_in_bounded_chunks(f: &Fixture) {
    fill_spells(&f.db, 10_000).await;
    let query =
        f.db.select_from("spell")
            .select(["id", "name"])
            .and_where("name", "like", "Charm %")
            .order_by("id")
            .compile()
            .unwrap();

    let (mut rows, mut chunks, mut last_id) = (0, 0, 0);
    for chunk in f.chunks(&query, 100).await {
        let chunk = chunk.unwrap();
        assert!(
            !chunk.rows.is_empty() && chunk.rows.len() <= 100,
            "chunk of {}",
            chunk.rows.len()
        );
        for row in &chunk.rows {
            let id = row.get::<i64>("id").unwrap();
            assert!(id > last_id, "rows arrive in order");
            last_id = id;
        }
        rows += chunk.rows.len();
        chunks += 1;
    }
    assert_eq!((rows, chunks), (10_000, 100));

    // A chunk size that does not divide the rows ends with a short chunk.
    let sizes: Vec<_> = f
        .chunks(&query, 3_000)
        .await
        .into_iter()
        .map(|chunk| chunk.unwrap().rows.len())
        .collect();
    assert_eq!(sizes, [3_000, 3_000, 3_000, 1_000]);
}

pub async fn an_empty_result_ends_without_a_chunk(f: &Fixture) {
    let query =
        f.db.select_from("wizard")
            .select_all()
            .and_where("id", "=", 0)
            .compile()
            .unwrap();
    assert!(f.chunks(&query, 5).await.is_empty());
}

pub async fn a_chunk_size_of_zero_streams_one_row_at_a_time(f: &Fixture) {
    let query = f.db.select_from("house").select_all().compile().unwrap();
    let sizes: Vec<_> = f
        .chunks(&query, 0)
        .await
        .into_iter()
        .map(|chunk| chunk.unwrap().rows.len())
        .collect();
    assert_eq!(sizes, [1, 1, 1, 1]);
}

pub async fn a_failing_statement_ends_the_stream_with_its_error(f: &Fixture) {
    let query = f.db.select_from("owl").select_all().compile().unwrap();
    let chunks = f.chunks(&query, 5).await;
    assert_eq!(chunks.len(), 1, "the error is the last item");
    assert!(matches!(chunks[0], Err(Error::Database(_))));
    // The connection is usable after the failed stream.
    assert_eq!(count(&f.db, "house").await, 4);
}

pub async fn a_statement_without_rows_streams_its_counts(f: &Fixture) {
    let query =
        f.db.update_table("wizard")
            .set("year", 6)
            .and_where("year", "=", 5)
            .compile()
            .unwrap();
    let chunks = f.chunks(&query, 5).await;
    assert_eq!(chunks.len(), 1);
    let result = chunks[0].as_ref().unwrap();
    assert!(result.rows.is_empty());
    assert_eq!(result.num_affected_rows, Some(3));
    // The statement ran and committed.
    let changed =
        f.db.select_from("wizard")
            .select("id")
            .and_where("year", "=", 6)
            .execute()
            .await
            .unwrap();
    assert_eq!(changed.len(), 4, "the three updated wizards and Cedric");
}

pub async fn a_write_streamed_inside_a_transaction_reports_its_count(f: &Fixture) {
    let query =
        f.db.update_table("wizard")
            .set("year", 6)
            .and_where("year", "=", 5)
            .compile()
            .unwrap();
    let mut connection = f.driver.acquire_connection().await.unwrap();
    connection
        .begin_transaction(TransactionSettings::default())
        .await
        .unwrap();
    let mut chunks = Vec::new();
    {
        let mut stream = connection.stream_query(&query, 5);
        while let Some(chunk) = poll_fn(|cx| stream.as_mut().poll_next(cx)).await {
            chunks.push(chunk);
        }
    }
    assert_eq!(chunks.len(), 1);
    let result = chunks[0].as_ref().unwrap();
    assert!(result.rows.is_empty());
    assert_eq!(result.num_affected_rows, Some(3));
    connection.rollback_transaction().await.unwrap();
    f.driver.release_connection(connection).await.unwrap();
}

pub async fn a_write_with_returning_keeps_its_changes_when_streamed(f: &Fixture) {
    let query =
        f.db.insert_into("house")
            .values([("name", "Durmstrang".into())])
            .returning("id")
            .compile()
            .unwrap();
    let chunks = f.chunks(&query, 10).await;
    assert_eq!(chunks.len(), 1);
    assert_eq!(chunks[0].as_ref().unwrap().rows.len(), 1);
    assert_eq!(count(&f.db, "house").await, 5);
}

pub async fn a_stream_inside_a_transaction_sees_its_rows_and_leaves_it_open(f: &Fixture) {
    let trx = f.db.start_transaction().execute().await.unwrap();
    trx.insert_into("spell")
        .values([("name", "Lumos".into())])
        .execute()
        .await
        .unwrap();
    let rows = collect(trx.select_from("spell").select("name").stream(2)).await;
    assert_eq!(rows.len(), 4, "the stream sees the uncommitted row");
    assert!(rows.iter().all(Result::is_ok));
    // The stream must not have ended the caller's transaction.
    trx.rollback().await.unwrap();
    assert_eq!(count(&f.db, "spell").await, 3);
}

pub async fn a_dropped_stream_frees_the_connection(f: &Fixture) {
    // More rounds than the pool holds, so a connection the stream keeps would run it dry.
    for round in 0..3 {
        let mut stream = pin!(f.db.select_from("wizard").select_all().stream(1));
        let first = poll_fn(|cx| stream.as_mut().poll_next(cx)).await;
        assert!(matches!(first, Some(Ok(_))), "round {round}");
    }
    assert_eq!(count(&f.db, "wizard").await, 6);
}

pub async fn a_dropped_chunk_stream_leaves_its_connection_usable(f: &Fixture) {
    fill_spells(&f.db, 10_000).await;
    let query = f.db.select_from("spell").select_all().compile().unwrap();
    let mut connection = f.driver.acquire_connection().await.unwrap();
    {
        let mut stream = connection.stream_query(&query, 10);
        let first = poll_fn(|cx| stream.as_mut().poll_next(cx)).await.unwrap().unwrap();
        assert_eq!(first.rows.len(), 10);
    }
    // The stream was dropped with rows left; the same connection runs the next query.
    assert_eq!(connection.execute_query(&query).await.unwrap().rows.len(), 10_003);
    f.driver.release_connection(connection).await.unwrap();
}

/// Polls `future` for `duration`, then drops it. The future must not finish: a long query is only
/// useful if it is still running when it is dropped.
async fn poll_for<F: Future>(future: F, duration: Duration) {
    let mut future = pin!(future);
    let until = Instant::now() + duration;
    poll_fn(|cx| {
        assert!(future.as_mut().poll(cx).is_pending(), "the long query finished");
        if Instant::now() >= until {
            return Poll::Ready(());
        }
        // Come back soon: the runtime that drives the connection gets its turn in between.
        std::thread::sleep(Duration::from_millis(1));
        cx.waker().wake_by_ref();
        Poll::Pending
    })
    .await;
}

/// Waits until every connection is free again, so no cancel is still on its way when the case ends
/// (a runtime that is dropped first would never send it, and the database would run the query on).
/// With one connection the next query has already had to take it.
async fn settle(f: &Fixture) {
    if f.profile.single_connection {
        return;
    }
    f.db.connection(async |first| {
        first.select_from("house").select("id").execute().await?;
        f.db.connection(async |second| second.select_from("house").select("id").execute().await.map(drop))
            .await
    })
    .await
    .unwrap();
}

/// Long enough for a statement to reach the database and start.
const STARTED: Duration = Duration::from_millis(200);

pub async fn a_dropped_long_query_is_interrupted(f: &Fixture) {
    for strategy in [
        None,
        Some(CancelStrategy::CancelQuery),
        Some(CancelStrategy::KillSession),
    ] {
        // More rounds than the pool holds: a query left running would keep its connection.
        for round in 0..3 {
            let mut query =
                f.db.select_from("house")
                    .select("id")
                    .and_where("id", "<", sql::raw(f.profile.endless_number));
            if let Some(strategy) = strategy {
                query = query.cancel_strategy(strategy);
            }
            poll_for(query.execute(), STARTED).await;
            let started = Instant::now();
            assert_eq!(count(&f.db, "house").await, 4, "{strategy:?}, round {round}");
            let waited = started.elapsed();
            assert!(waited < Duration::from_secs(2), "{strategy:?}: waited {waited:?}");
        }
        settle(f).await;
    }
}

pub async fn a_dropped_long_stream_is_interrupted(f: &Fixture) {
    for round in 0..3 {
        // The statement yields no row before it ends, so only the cancel ends it.
        let mut stream = Box::pin(
            f.db.select_from("house")
                .select("id")
                .and_where("id", "<", sql::raw(f.profile.endless_number))
                .stream(10),
        );
        poll_for(poll_fn(|cx| stream.as_mut().poll_next(cx)), STARTED).await;
        drop(stream);
        let started = Instant::now();
        assert_eq!(count(&f.db, "house").await, 4, "round {round}");
        assert!(started.elapsed() < Duration::from_secs(2));
    }
    settle(f).await;
}

pub async fn ignore_query_lets_the_statement_finish(f: &Fixture) {
    let update =
        f.db.update_table("spell")
            .set("incantation", "Done")
            .and_where("id", "<", sql::raw(f.profile.slow_number))
            .cancel_strategy(CancelStrategy::IgnoreQuery);
    poll_for(update.execute(), STARTED).await;
    drop(update);
    // The statement runs on and commits. Where one connection serves everyone, the next caller waits
    // behind it; with a pool the change shows once it commits.
    let started = Instant::now();
    loop {
        let done =
            f.db.select_from("spell")
                .select("id")
                .and_where("incantation", "=", "Done")
                .execute()
                .await;
        match done {
            Ok(rows) if rows.len() == 3 => break,
            Ok(_) | Err(Error::ConnectionBusy) => {}
            Err(error) => panic!("{error:?}"),
        }
        assert!(started.elapsed() < Duration::from_secs(10), "the statement never finished");
        poll_for(std::future::pending::<()>(), Duration::from_millis(50)).await;
    }
}
