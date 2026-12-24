//! Streams, and queries dropped while they run.

#![allow(missing_docs)]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::{Arc, Mutex, Once};
use std::task::Poll;
use std::time::{Duration, Instant};

use futures_core::Stream;
use kiseri::driver::{CancelStrategy, TransactionSettings};
use kiseri::sql;
use kiseri::{Error, FromRow, Kiseri, QueryCreator, Result, Value};
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Metadata, Subscriber};

use crate::Fixture;

/// Adds `total` spells named `Charm 1` and so on, after the three of the seed.
async fn fill_spells(db: &Kiseri, total: usize) {
    // In batches: a database limits the rows of one insert, or its parameters (SQL Server takes
    // 1,000 rows and 2,100 parameters).
    for first in (1..=total).step_by(500) {
        let rows: Vec<_> = (first..(first + 500).min(total + 1))
            .map(|i| [("name", Value::from(format!("Charm {i}")))])
            .collect();
        db.insert_into("spell").values(rows).execute_result().await.unwrap();
    }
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

/// Decoding a text column as an integer fails on the first row.
#[derive(Debug, FromRow)]
#[allow(dead_code)]
struct SpellNumber {
    name: i64,
}

pub async fn a_decode_error_ends_the_stream_and_frees_its_connection(f: &Fixture) {
    fill_spells(&f.db, 20).await;
    let mut stream = pin!(f.db.select_from("spell").select(["name"]).stream_as::<SpellNumber>(2));
    let first = poll_fn(|cx| stream.as_mut().poll_next(cx)).await;
    assert!(matches!(first, Some(Err(Error::Decode { .. }))));
    // The stream is still alive: the rest of the result is read and dropped, and the
    // connection is back before the stream is.
    assert!(poll_fn(|cx| stream.as_mut().poll_next(cx)).await.is_none());
    assert_eq!(count(&f.db, "spell").await, 23);
}

pub async fn a_decode_error_leaves_the_transaction_usable(f: &Fixture) {
    if super::refuses_transactions(f).await {
        return;
    }
    fill_spells(&f.db, 20).await;
    let trx = f.db.start_transaction().execute().await.unwrap();
    let mut stream = pin!(trx.select_from("spell").select(["name"]).stream_as::<SpellNumber>(2));
    let first = poll_fn(|cx| stream.as_mut().poll_next(cx)).await;
    assert!(matches!(first, Some(Err(Error::Decode { .. }))));
    assert!(poll_fn(|cx| stream.as_mut().poll_next(cx)).await.is_none());
    // Waits for the stream's connection, so it hangs if the stream still holds it.
    let removed = trx
        .delete_from("spell")
        .and_where("name", "like", "Charm %")
        .execute_result()
        .await
        .unwrap();
    assert_eq!(removed.num_deleted_rows, 20);
    trx.commit().await.unwrap();
    assert_eq!(count(&f.db, "spell").await, 3);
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

pub async fn a_stream_that_ends_on_an_error_frees_its_connection_at_the_end(f: &Fixture) {
    // The stream is still alive: the connection must be back before it is dropped.
    let mut stream = pin!(f.db.select_from("owl").select_all().stream(2));
    let first = poll_fn(|cx| stream.as_mut().poll_next(cx)).await;
    assert!(matches!(first, Some(Err(Error::Database(_)))));
    assert!(poll_fn(|cx| stream.as_mut().poll_next(cx)).await.is_none());
    assert_eq!(count(&f.db, "house").await, 4);
}

pub async fn a_stream_that_ends_on_an_error_does_not_hold_up_its_transaction(f: &Fixture) {
    if super::refuses_transactions(f).await {
        return;
    }
    let trx = f.db.start_transaction().execute().await.unwrap();
    let mut stream = pin!(trx.select_from("owl").select_all().stream(2));
    let first = poll_fn(|cx| stream.as_mut().poll_next(cx)).await;
    assert!(matches!(first, Some(Err(Error::Database(_)))));
    assert!(poll_fn(|cx| stream.as_mut().poll_next(cx)).await.is_none());
    // Waits for the stream's connection, so it hangs if the stream still holds it.
    trx.rollback().await.unwrap();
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
    assert_eq!(result.num_affected_rows, f.profile.change_counts.then_some(3));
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
    if super::refuses_transactions(f).await {
        return;
    }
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
    let insert = || f.db.insert_into("house").values([("name", "Durmstrang".into())]);
    // Without `returning` the stream carries the count and no rows.
    let (query, rows) = if f.profile.returning_insert {
        (insert().returning("id").compile().unwrap(), 1)
    } else {
        assert!(matches!(
            insert().returning("id").compile(),
            Err(Error::UnsupportedClause { .. })
        ));
        (insert().compile().unwrap(), 0)
    };
    let chunks = f.chunks(&query, 10).await;
    assert_eq!(chunks.len(), 1);
    assert_eq!(chunks[0].as_ref().unwrap().rows.len(), rows);
    assert_eq!(count(&f.db, "house").await, 5);
}

pub async fn a_stream_inside_a_transaction_sees_its_rows_and_leaves_it_open(f: &Fixture) {
    if super::refuses_transactions(f).await {
        return;
    }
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

/// The wait for a slow statement to end on its own. Its cost depends on the server's host, and a
/// passing case never waits this long, so the limit only has to end a run that would hang.
const FINISHED: Duration = Duration::from_secs(60);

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
    let done = async || {
        f.db.select_from("spell")
            .select("id")
            .and_where("incantation", "=", "Done")
            .execute()
            .await
    };
    if !f.profile.ignore_query_finishes {
        // The database cancels the statement with its caller: wait past the time the slow statement
        // needs, and the change never lands.
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(3) {
            match done().await {
                Ok(rows) => assert!(rows.is_empty(), "the statement finished"),
                Err(Error::ConnectionBusy) => {}
                Err(error) => panic!("{error:?}"),
            }
            poll_for(std::future::pending::<()>(), Duration::from_millis(100)).await;
        }
        return;
    }
    // The statement runs on and commits. Where one connection serves everyone, the next caller waits
    // behind it; with a pool the change shows once it commits.
    let started = Instant::now();
    loop {
        match done().await {
            Ok(rows) if rows.len() == 3 => break,
            Ok(_) | Err(Error::ConnectionBusy) => {}
            Err(error) => panic!("{error:?}"),
        }
        assert!(started.elapsed() < FINISHED, "the statement never finished");
        poll_for(std::future::pending::<()>(), Duration::from_millis(50)).await;
    }
}

type Fields = BTreeMap<String, String>;
type Events = Arc<Mutex<Vec<(Level, Fields)>>>;

thread_local! {
    /// Where the events of the case now polling on this thread go.
    static SINK: RefCell<Option<Events>> = const { RefCell::new(None) };
}

/// The process-wide subscriber: it keeps each event's level and fields as text in the sink of the
/// thread that emitted it. A global one, because `tracing` caches whether a call site is enabled,
/// and with a subscriber per case, cases running at once on other threads could leave a call site
/// cached as disabled while a case was waiting for its event.
struct Capture;

struct Collect<'a>(&'a mut Fields);

impl Visit for Collect<'_> {
    fn record_str(&mut self, field: &Field, value: &str) {
        self.0.insert(field.name().to_owned(), value.to_owned());
    }

    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        self.0.insert(field.name().to_owned(), format!("{value:?}"));
    }
}

impl Subscriber for Capture {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }

    fn record(&self, _: &Id, _: &Record<'_>) {}

    fn record_follows_from(&self, _: &Id, _: &Id) {}

    fn event(&self, event: &Event<'_>) {
        SINK.with(|sink| {
            if let Some(events) = &*sink.borrow() {
                let mut fields = Fields::new();
                event.record(&mut Collect(&mut fields));
                events
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .push((*event.metadata().level(), fields));
            }
        });
    }

    fn enter(&self, _: &Id) {}

    fn exit(&self, _: &Id) {}
}

/// Runs `body` and returns the events of its polls whose SQL selects from `table`. The sink is
/// set around each poll, so it follows the future across the awaits of any runtime and never
/// outlives the case.
async fn events_of(f: &Fixture, table: &str, body: impl Future<Output = ()>) -> Vec<(Level, Fields)> {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        tracing::subscriber::set_global_default(Capture).expect("no other subscriber is set in the test process");
    });
    let events = Events::default();
    let mut body = pin!(body);
    poll_fn(|cx| {
        SINK.with(|sink| *sink.borrow_mut() = Some(Arc::clone(&events)));
        let polled = body.as_mut().poll(cx);
        SINK.with(|sink| *sink.borrow_mut() = None);
        polled
    })
    .await;
    // The table as the dialect quotes it, from a statement compiled for it.
    let compiled = f.db.select_from(table).select_all().compile().unwrap().sql;
    let marker = compiled[compiled.find("from ").expect("a select has a from clause")..].to_owned();
    let events = events.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    events
        .iter()
        .filter(|(_, fields)| fields.get("sql").is_some_and(|sql| sql.contains(&marker)))
        .cloned()
        .collect()
}

pub async fn a_dropped_stream_logs_one_cancelled_event_with_the_rows_read(f: &Fixture) {
    fill_spells(&f.db, 1000).await;
    let events = events_of(f, "spell", async {
        let mut stream = pin!(f.db.select_from("spell").select_all().stream(100));
        assert!(matches!(poll_fn(|cx| stream.as_mut().poll_next(cx)).await, Some(Ok(_))));
    })
    .await;
    assert_eq!(events.len(), 1, "{events:?}");
    let (level, fields) = &events[0];
    assert_eq!(*level, Level::DEBUG);
    assert_eq!(fields["outcome"], "cancelled");
    assert_eq!(fields["rows"], "100", "the chunk read before the drop");
    // The connection went back: another query runs at once.
    assert_eq!(count(&f.db, "spell").await, 1003);
}

pub async fn a_stream_read_to_its_end_logs_one_ok_event(f: &Fixture) {
    let events = events_of(f, "house", async {
        let rows = collect(f.db.select_from("house").select_all().stream(2)).await;
        assert_eq!(rows.len(), 4);
    })
    .await;
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].0, Level::DEBUG);
    assert_eq!(events[0].1["outcome"], "ok");
    assert_eq!(events[0].1["rows"], "4");
}

pub async fn a_failing_stream_logs_one_error_event(f: &Fixture) {
    let events = events_of(f, "owl", async {
        let items = collect(f.db.select_from("owl").select_all().stream(2)).await;
        assert!(matches!(items[..], [Err(Error::Database(_))]));
    })
    .await;
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].0, Level::ERROR);
    assert_eq!(events[0].1["outcome"], "database_error");
}
