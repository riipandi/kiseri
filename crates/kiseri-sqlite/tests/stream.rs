//! Streaming rows in chunks.

#![cfg(feature = "driver")]

mod common;

use std::pin::Pin;
use std::time::{Duration, Instant};

use futures_core::Stream;
use kiseri::driver::{Driver, QueryResult};
use kiseri::{Error, Result};

use common::{block_on, raw, run, seeded};

/// Pulls the next chunk of a stream on the current thread.
fn next(stream: &mut (impl Stream<Item = Result<QueryResult>> + Unpin)) -> Option<Result<QueryResult>> {
    block_on(std::future::poll_fn(|cx| Pin::new(&mut *stream).poll_next(cx)))
}

const FILL: &[&str] = &["insert into spell (name)
    with recursive n(i) as (select 1 union all select i + 1 from n where i < 10000)
    select 'Charm ' || i from n"];

#[test]
fn ten_thousand_rows_arrive_in_bounded_chunks() {
    let (driver, db) = seeded();
    block_on(run(&driver, FILL)).unwrap();
    let query = db
        .select_from("spell")
        .select(["id", "name"])
        .where_("name", "like", "Charm %")
        .compile()
        .unwrap();

    let mut connection = block_on(driver.acquire_connection()).unwrap();
    let mut stream = connection.stream_query(&query, 100);
    let (mut rows, mut chunks) = (0, 0);
    while let Some(chunk) = next(&mut stream) {
        let chunk = chunk.unwrap();
        assert!(
            !chunk.rows.is_empty() && chunk.rows.len() <= 100,
            "chunk of {}",
            chunk.rows.len()
        );
        rows += chunk.rows.len();
        chunks += 1;
    }
    assert_eq!((rows, chunks), (10_000, 100));
}

#[test]
fn a_dropped_stream_stops_the_worker_and_frees_the_connection() {
    let (driver, db) = seeded();
    block_on(run(&driver, FILL)).unwrap();
    let query = db.select_from("spell").select_all().compile().unwrap();
    {
        let mut connection = block_on(driver.acquire_connection()).unwrap();
        let mut stream = connection.stream_query(&query, 10);
        assert_eq!(next(&mut stream).unwrap().unwrap().rows.len(), 10);
    }
    // The worker was blocked on a full buffer; the dropped stream released it, so this does not wait.
    let started = Instant::now();
    let count = block_on(db.select_from("house").select_all().execute()).unwrap();
    assert_eq!(count.len(), 4);
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn an_empty_result_ends_without_a_chunk() {
    let (driver, db) = seeded();
    let query = db
        .select_from("wizard")
        .select_all()
        .where_("id", "=", 0)
        .compile()
        .unwrap();
    let mut connection = block_on(driver.acquire_connection()).unwrap();
    let mut stream = connection.stream_query(&query, 5);
    assert!(next(&mut stream).is_none());
}

#[test]
fn a_chunk_size_of_zero_streams_one_row_at_a_time() {
    let (driver, db) = seeded();
    let query = db.select_from("house").select_all().compile().unwrap();
    let mut connection = block_on(driver.acquire_connection()).unwrap();
    let mut stream = connection.stream_query(&query, 0);
    let mut sizes = Vec::new();
    while let Some(chunk) = next(&mut stream) {
        sizes.push(chunk.unwrap().rows.len());
    }
    assert_eq!(sizes, [1, 1, 1, 1]);
}

#[test]
fn a_failing_statement_ends_the_stream_with_its_error() {
    let (driver, _db) = seeded();
    let mut connection = block_on(driver.acquire_connection()).unwrap();
    let query = raw("select * from owl");
    let mut stream = connection.stream_query(&query, 5);
    assert!(matches!(next(&mut stream), Some(Err(Error::Database(_)))));
    assert!(next(&mut stream).is_none());
}

#[test]
fn a_statement_without_rows_streams_its_counts() {
    let (driver, _db) = seeded();
    let mut connection = block_on(driver.acquire_connection()).unwrap();
    let query = raw("update wizard set year = 6 where year = 5");
    let mut stream = connection.stream_query(&query, 5);
    let result = next(&mut stream).unwrap().unwrap();
    assert_eq!(result.num_affected_rows, Some(3));
    assert!(next(&mut stream).is_none());
}
