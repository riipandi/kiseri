//! Transactions, pinned connections, streams, and cancellation through the executor, over a driver
//! that records what happens to its connections.

mod common;

use std::future::{Future, poll_fn};
use std::pin::{Pin, pin};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};

use futures_core::Stream;
use kiseri::driver::{BoxFuture, BoxStream, DatabaseConnection, Driver, QueryResult, TransactionSettings};
use kiseri::{
    AccessMode, CancelStrategy, CompiledQuery, Error, FromRow, IsolationLevel, Kiseri, Result, Row, Value, sql,
};
use kiseri_postgres::PostgresDialect;

use common::block_on;

/// Everything the fake driver saw, in order.
#[derive(Default)]
struct Events(Mutex<Vec<String>>);

impl Events {
    fn push(&self, event: impl Into<String>) {
        self.0.lock().unwrap().push(event.into());
    }

    fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
}

struct FakeDriver {
    events: Arc<Events>,
}

/// A connection that fails a query containing `fail`, hangs on one containing `hang`, and ends its
/// transaction on its own (as SQLite does after some errors) on one containing `rollback_by_db`
/// (the query fails too) or `silent_rollback` (it succeeds).
struct FakeConnection {
    events: Arc<Events>,
    in_transaction: bool,
    ended: bool,
}

impl Driver for FakeDriver {
    fn acquire_connection(&self) -> BoxFuture<'_, Result<Box<dyn DatabaseConnection>>> {
        self.events.push("acquire");
        let connection = FakeConnection {
            events: Arc::clone(&self.events),
            in_transaction: false,
            ended: false,
        };
        Box::pin(async move { Ok(Box::new(connection) as Box<dyn DatabaseConnection>) })
    }

    fn release_connection(&self, connection: Box<dyn DatabaseConnection>) -> BoxFuture<'_, Result<()>> {
        self.events.push("release");
        drop(connection);
        Box::pin(async { Ok(()) })
    }
}

/// Pending once, so two futures on one connection interleave if nothing serializes them.
async fn yield_once() {
    let mut yielded = false;
    poll_fn(|cx| {
        if yielded {
            return Poll::Ready(());
        }
        yielded = true;
        cx.waker().wake_by_ref();
        Poll::Pending
    })
    .await;
}

impl DatabaseConnection for FakeConnection {
    fn execute_query<'a>(&'a mut self, query: &'a CompiledQuery) -> BoxFuture<'a, Result<QueryResult>> {
        Box::pin(async move {
            self.events.push(format!("start {}", query.sql));
            yield_once().await;
            if query.sql.contains("hang") {
                std::future::pending::<()>().await;
            }
            self.events.push(format!("end {}", query.sql));
            if query.sql.contains("rollback_by_db") {
                self.ended = true;
                self.in_transaction = false;
                return Err(Error::NoResult);
            }
            if query.sql.contains("silent_rollback") {
                self.ended = true;
                self.in_transaction = false;
            }
            if query.sql.contains("fail") {
                return Err(Error::NoResult);
            }
            Ok(QueryResult::default())
        })
    }

    fn stream_query<'a>(
        &'a mut self,
        query: &'a CompiledQuery,
        chunk_size: usize,
    ) -> BoxStream<'a, Result<QueryResult>> {
        self.events.push(format!("stream {} {chunk_size}", query.sql));
        let rows: Vec<Row> = (1..=5).map(row).collect();
        let chunks = rows
            .chunks(chunk_size)
            .map(|rows| QueryResult {
                rows: rows.to_vec(),
                ..QueryResult::default()
            })
            .collect();
        Box::pin(Chunks::new(chunks, query.sql.contains("hang")))
    }

    fn begin_transaction(&mut self, settings: TransactionSettings) -> BoxFuture<'_, Result<()>> {
        self.in_transaction = true;
        self.events.push(format!(
            "begin {:?} {:?}",
            settings.isolation_level.map(|level| level.to_string()),
            settings.access_mode.map(|mode| mode.to_string())
        ));
        Box::pin(async { Ok(()) })
    }

    fn commit_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            if self.ended {
                self.in_transaction = false;
                self.events.push("commit refused");
                return Err(Error::TransactionAborted);
            }
            self.in_transaction = false;
            self.events.push("commit");
            Ok(())
        })
    }

    fn rollback_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        self.in_transaction = false;
        self.events.push("rollback");
        Box::pin(async { Ok(()) })
    }

    fn abort_query(self: Box<Self>, strategy: CancelStrategy) {
        self.events.push(format!("abort {strategy:?}"));
    }

    fn transaction_ended(&self) -> bool {
        self.ended
    }
}

impl Drop for FakeConnection {
    fn drop(&mut self) {
        self.events.push(if self.in_transaction {
            "drop mid-transaction"
        } else {
            "drop"
        });
    }
}

struct Number;
struct Name;

impl FromRow for Number {
    fn from_row(row: &Row) -> Result<Self> {
        row.get::<i64>("n").map(|_| Number)
    }
}

impl FromRow for Name {
    fn from_row(row: &Row) -> Result<Self> {
        row.get::<String>("n").map(|_| Name)
    }
}

fn row(n: i64) -> Row {
    Row::new(Arc::from(vec![String::from("n")]), vec![Value::I64(n)])
}

/// Yields its chunks, then ends, or, for a hanging query, waits forever after the first one.
struct Chunks {
    chunks: std::vec::IntoIter<QueryResult>,
    hang: bool,
    sent: usize,
}

impl Chunks {
    fn new(chunks: Vec<QueryResult>, hang: bool) -> Self {
        Self {
            chunks: chunks.into_iter(),
            hang,
            sent: 0,
        }
    }
}

impl Stream for Chunks {
    type Item = Result<QueryResult>;

    fn poll_next(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        if self.hang && self.sent >= 1 {
            return Poll::Pending;
        }
        self.sent += 1;
        Poll::Ready(self.chunks.next().map(Ok))
    }
}

fn fixture() -> (Kiseri, Arc<Events>) {
    let events = Arc::new(Events::default());
    let db = Kiseri::new(PostgresDialect::new(FakeDriver {
        events: Arc::clone(&events),
    }));
    (db, events)
}

/// Polls `future` once on a waker that does nothing and reports whether it finished.
fn poll_once<F: Future>(future: Pin<&mut F>) -> bool {
    future.poll(&mut Context::from_waker(Waker::noop())).is_ready()
}

/// A user error type that Kiseri errors convert into.
#[derive(Debug)]
enum SpellError {
    Kiseri(Error),
    Forbidden,
}

impl From<Error> for SpellError {
    fn from(error: Error) -> Self {
        Self::Kiseri(error)
    }
}

#[test]
fn a_transaction_commits_when_the_closure_returns_ok() {
    let (db, events) = fixture();
    let value = block_on(db.transaction().execute(async |trx| {
        trx.select_from("wizard").select_all().execute().await?;
        trx.delete_from("spell").execute().await?;
        Ok::<_, Error>("Alohomora")
    }))
    .unwrap();
    assert_eq!(value, "Alohomora");
    assert_eq!(
        events.take(),
        [
            "acquire",
            "begin None None",
            r#"start select * from "wizard""#,
            r#"end select * from "wizard""#,
            r#"start delete from "spell""#,
            r#"end delete from "spell""#,
            "commit",
            "release",
            "drop",
        ]
    );
}

#[test]
fn a_raw_statement_runs_on_the_connection_of_its_transaction() {
    let (db, events) = fixture();
    block_on(db.transaction().execute(async |trx| {
        sql::raw(r#"create view "gryffindor" as select 1"#).execute(trx).await?;
        trx.delete_from("spell").execute().await?;
        Ok::<_, Error>(())
    }))
    .unwrap();
    assert_eq!(
        events.take(),
        [
            "acquire",
            "begin None None",
            r#"start create view "gryffindor" as select 1"#,
            r#"end create view "gryffindor" as select 1"#,
            r#"start delete from "spell""#,
            r#"end delete from "spell""#,
            "commit",
            "release",
            "drop",
        ]
    );
}

#[test]
fn a_failed_raw_statement_rolls_the_transaction_back() {
    let (db, events) = fixture();
    let result = block_on(db.transaction().execute(async |trx| {
        sql::raw("select fail").execute(trx).await?;
        Ok::<_, SpellError>(())
    }));
    assert!(matches!(result, Err(SpellError::Kiseri(Error::NoResult))));
    assert!(events.take().contains(&"rollback".to_owned()));
}

#[test]
fn a_transaction_rolls_back_when_the_closure_returns_err() {
    let (db, events) = fixture();
    let result = block_on(db.transaction().execute(async |trx| {
        trx.delete_from("spell").execute().await?;
        Err::<(), _>(SpellError::Forbidden)
    }));
    assert!(matches!(result, Err(SpellError::Forbidden)));
    let log = events.take();
    assert!(log.contains(&"rollback".to_owned()) && !log.contains(&"commit".to_owned()));
    assert_eq!(&log[log.len() - 2..], ["release", "drop"]);
}

#[test]
fn a_failed_query_inside_the_closure_rolls_back_through_the_question_mark() {
    let (db, events) = fixture();
    let result = block_on(db.transaction().execute(async |trx| {
        trx.delete_from("fail").execute().await?;
        Ok::<_, SpellError>(())
    }));
    assert!(matches!(result, Err(SpellError::Kiseri(Error::NoResult))));
    assert!(events.take().contains(&"rollback".to_owned()));
}

#[test]
fn a_builder_that_outlives_the_closure_fails_after_the_transaction_ended() {
    let (db, _events) = fixture();
    let leaked = block_on(
        db.transaction()
            .execute(async |trx| Ok::<_, Error>(trx.select_from("wizard").select_all())),
    )
    .unwrap();
    assert!(matches!(block_on(leaked.execute()), Err(Error::TransactionCommitted)));
}

#[test]
fn a_controlled_transaction_passes_its_settings_to_begin() {
    let (db, events) = fixture();
    let trx = block_on(
        db.start_transaction()
            .set_isolation_level(IsolationLevel::Serializable)
            .set_access_mode(AccessMode::ReadOnly)
            .execute(),
    )
    .unwrap();
    block_on(trx.commit()).unwrap();
    let log = events.take();
    assert_eq!(log[1], r#"begin Some("serializable") Some("read only")"#);
}

#[test]
fn a_closure_transaction_passes_its_settings_to_begin() {
    let (db, events) = fixture();
    block_on(
        db.transaction()
            .set_isolation_level(IsolationLevel::ReadUncommitted)
            .set_access_mode(AccessMode::ReadOnly)
            .execute(async |trx| trx.select_from("wizard").select_all().execute().await),
    )
    .unwrap();
    assert_eq!(events.take()[1], r#"begin Some("read uncommitted") Some("read only")"#);

    block_on(
        db.transaction()
            .set_isolation_level(IsolationLevel::Serializable)
            .set_isolation_level(IsolationLevel::Snapshot)
            .execute(async |_| Ok::<_, Error>(())),
    )
    .unwrap();
    assert_eq!(events.take()[1], r#"begin Some("snapshot") None"#);

    block_on(db.transaction().execute(async |_| Ok::<_, Error>(()))).unwrap();
    assert_eq!(events.take()[1], "begin None None");
}

#[test]
fn savepoint_names_are_quoted_as_identifiers() {
    let (db, events) = fixture();
    let trx = block_on(db.start_transaction().execute()).unwrap();
    let hostile = r#"a"; drop table wizard; --"#;
    block_on(trx.savepoint(hostile)).unwrap();
    block_on(trx.savepoint("after_lumos")).unwrap();
    block_on(trx.rollback_to_savepoint("after_lumos")).unwrap();
    block_on(trx.release_savepoint("after_lumos")).unwrap();
    block_on(trx.commit()).unwrap();
    let starts: Vec<String> = events
        .take()
        .into_iter()
        .filter_map(|event| event.strip_prefix("start ").map(str::to_owned))
        .collect();
    assert_eq!(
        starts,
        [
            r#"savepoint "a""; drop table wizard; --""#,
            r#"savepoint "after_lumos""#,
            r#"rollback to "after_lumos""#,
            r#"release "after_lumos""#,
        ]
    );
}

/// Postgres's compiler and introspector with T-SQL's savepoint statements, over the fake driver.
struct TsqlSavepointDialect {
    events: Arc<Events>,
}

impl kiseri::dialect::Dialect for TsqlSavepointDialect {
    fn create_query_compiler(&self) -> Arc<dyn kiseri::query_compiler::QueryCompiler> {
        PostgresDialect::compile_only().create_query_compiler()
    }

    fn create_adapter(&self) -> Arc<dyn kiseri::dialect::DialectAdapter> {
        Arc::new(common::MssqlTestAdapter)
    }

    fn create_introspector(&self) -> Arc<dyn kiseri::introspection::DatabaseIntrospector> {
        PostgresDialect::compile_only().create_introspector()
    }

    fn create_driver(&self) -> Arc<dyn Driver> {
        Arc::new(FakeDriver {
            events: Arc::clone(&self.events),
        })
    }
}

#[test]
fn a_dialect_with_its_own_savepoint_statements_sends_them_in_order() {
    use kiseri::dialect::Dialect as _;
    let events = Arc::new(Events::default());
    let db = Kiseri::new(TsqlSavepointDialect {
        events: Arc::clone(&events),
    });
    let trx = block_on(db.start_transaction().execute()).unwrap();
    block_on(trx.savepoint("after_lumos")).unwrap();
    block_on(trx.rollback_to_savepoint("after_lumos")).unwrap();
    block_on(trx.rollback_to_savepoint("after_lumos")).unwrap();
    // T-SQL has no release: nothing is sent.
    block_on(trx.release_savepoint("after_lumos")).unwrap();
    block_on(trx.commit()).unwrap();
    let starts: Vec<String> = events
        .take()
        .into_iter()
        .filter_map(|event| event.strip_prefix("start ").map(str::to_owned))
        .collect();
    assert_eq!(
        starts,
        [
            r#"save transaction "after_lumos""#,
            r#"rollback transaction "after_lumos""#,
            r#"save transaction "after_lumos""#,
            r#"rollback transaction "after_lumos""#,
            r#"save transaction "after_lumos""#,
        ]
    );
    let _ = PostgresDialect::compile_only().create_adapter();
}

#[test]
fn a_committed_transaction_refuses_more_use() {
    let (db, _events) = fixture();
    let trx = block_on(db.start_transaction().execute()).unwrap();
    block_on(trx.commit()).unwrap();
    assert!(trx.is_committed() && !trx.is_rolled_back());
    assert!(matches!(
        block_on(trx.select_from("wizard").select_all().execute()),
        Err(Error::TransactionCommitted)
    ));
    assert!(matches!(block_on(trx.commit()), Err(Error::TransactionCommitted)));
    assert!(matches!(block_on(trx.savepoint("s")), Err(Error::TransactionCommitted)));
}

#[test]
fn a_rolled_back_transaction_refuses_more_use() {
    let (db, events) = fixture();
    let trx = block_on(db.start_transaction().execute()).unwrap();
    block_on(trx.rollback()).unwrap();
    assert!(trx.is_rolled_back() && !trx.is_committed());
    assert!(matches!(
        block_on(trx.select_from("wizard").select_all().execute()),
        Err(Error::TransactionAborted)
    ));
    assert!(matches!(block_on(trx.rollback()), Err(Error::TransactionAborted)));
    assert!(matches!(block_on(trx.commit()), Err(Error::TransactionAborted)));
    assert_eq!(&events.take().last_chunk::<2>().unwrap()[..], ["release", "drop"]);
}

#[test]
fn a_transaction_the_database_ended_is_aborted() {
    let (db, events) = fixture();
    let trx = block_on(db.start_transaction().execute()).unwrap();
    let failed = block_on(trx.delete_from("rollback_by_db").execute());
    assert!(matches!(failed, Err(Error::NoResult)), "the query's own error comes back");
    assert!(trx.is_rolled_back());
    assert!(matches!(
        block_on(trx.select_from("wizard").select_all().execute()),
        Err(Error::TransactionAborted)
    ));
    assert!(matches!(block_on(trx.commit()), Err(Error::TransactionAborted)));
    assert_eq!(events.take().last().map(String::as_str), Some("drop"));
}

#[test]
fn a_commit_the_database_refuses_aborts_the_transaction() {
    let (db, events) = fixture();
    let trx = block_on(db.start_transaction().execute()).unwrap();
    // The database ends the transaction without an error the executor can see, so the commit is
    // where it shows.
    block_on(trx.delete_from("silent_rollback").execute()).unwrap();
    assert!(!trx.is_rolled_back());
    assert!(matches!(block_on(trx.commit()), Err(Error::TransactionAborted)));
    assert!(trx.is_rolled_back());
    assert!(events.take().contains(&"commit refused".to_owned()));
}

#[test]
fn a_dropped_controlled_transaction_hands_a_mid_transaction_connection_back() {
    let (db, events) = fixture();
    let trx = block_on(db.start_transaction().execute()).unwrap();
    block_on(trx.delete_from("spell").execute()).unwrap();
    events.take();
    drop(trx);
    assert_eq!(events.take(), ["drop mid-transaction"]);
}

#[test]
fn a_dropped_controlled_transaction_ends_even_with_a_builder_alive() {
    let (db, events) = fixture();
    let trx = block_on(db.start_transaction().execute()).unwrap();
    let kept = trx.select_from("wizard").select_all();
    events.take();
    drop(trx);
    assert_eq!(events.take(), ["drop mid-transaction"]);
    assert!(matches!(block_on(kept.execute()), Err(Error::TransactionAborted)));
}

#[test]
fn a_dropped_transaction_future_rolls_back() {
    let (db, events) = fixture();
    {
        let future = db.transaction().execute(async |trx| {
            trx.delete_from("spell").execute().await?;
            std::future::pending::<()>().await;
            Ok::<_, Error>(())
        });
        let mut future = pin!(future);
        for _ in 0..10 {
            if poll_once(future.as_mut()) {
                break;
            }
        }
    }
    let log = events.take();
    assert_eq!(log.last().map(String::as_str), Some("drop mid-transaction"), "{log:?}");
}

#[test]
fn the_pinned_connection_runs_queries_one_at_a_time() {
    let (db, events) = fixture();
    block_on(db.connection(async |conn| {
        let first = conn.select_from("wizard").select_all();
        let second = conn.select_from("spell").select_all();
        let (a, b) = (first.execute(), second.execute());
        let (mut a, mut b) = (pin!(a), pin!(b));
        let (mut a_done, mut b_done) = (false, false);
        while !(a_done && b_done) {
            a_done = a_done || poll_once(a.as_mut());
            b_done = b_done || poll_once(b.as_mut());
        }
        Ok::<_, Error>(())
    }))
    .unwrap();
    assert_eq!(
        events.take(),
        [
            "acquire",
            r#"start select * from "wizard""#,
            r#"end select * from "wizard""#,
            r#"start select * from "spell""#,
            r#"end select * from "spell""#,
            "release",
            "drop",
        ]
    );
}

#[test]
fn a_connection_block_gives_the_connection_back_and_then_refuses_its_builders() {
    let (db, events) = fixture();
    let leaked = block_on(db.connection(async |conn| Ok::<_, Error>(conn.select_from("wizard").select_all()))).unwrap();
    assert_eq!(events.take(), ["acquire", "release", "drop"]);
    assert!(matches!(block_on(leaked.execute()), Err(Error::Driver(_))));
}

#[test]
fn dropping_a_query_mid_flight_aborts_it_with_the_dialect_strategy() {
    let (db, events) = fixture();
    let query = db.select_from("hang").select_all();
    {
        let future = query.execute();
        let mut future = pin!(future);
        assert!(!poll_once(future.as_mut()));
        assert!(!poll_once(future.as_mut()));
    }
    assert_eq!(
        events.take(),
        ["acquire", r#"start select * from "hang""#, "abort CancelQuery", "drop"]
    );
}

#[test]
fn a_builder_overrides_the_strategy_and_a_dialect_sets_the_default() {
    let (db, events) = fixture();
    let query = db
        .select_from("hang")
        .select_all()
        .cancel_strategy(CancelStrategy::KillSession);
    let future = query.execute();
    {
        let mut future = pin!(future);
        assert!(!poll_once(future.as_mut()));
    }
    assert!(events.take().contains(&"abort KillSession".to_owned()));

    let events = Arc::new(Events::default());
    let db = Kiseri::new(
        PostgresDialect::new(FakeDriver {
            events: Arc::clone(&events),
        })
        .cancel_strategy(CancelStrategy::IgnoreQuery),
    );
    let query = db.select_from("hang").select_all();
    {
        let future = query.execute();
        let mut future = pin!(future);
        assert!(!poll_once(future.as_mut()));
    }
    assert!(events.take().contains(&"abort IgnoreQuery".to_owned()));
}

#[test]
fn a_finished_query_is_released_not_aborted() {
    let (db, events) = fixture();
    block_on(db.select_from("wizard").select_all().execute()).unwrap();
    let log = events.take();
    assert!(log.contains(&"release".to_owned()));
    assert!(!log.iter().any(|event| event.starts_with("abort")));
}

#[test]
fn a_query_dropped_inside_a_transaction_aborts_the_transaction() {
    let (db, events) = fixture();
    let trx = block_on(db.start_transaction().execute()).unwrap();
    {
        let query = trx.select_from("hang").select_all();
        let future = query.execute();
        let mut future = pin!(future);
        assert!(!poll_once(future.as_mut()));
    }
    assert!(events.take().contains(&"abort CancelQuery".to_owned()));
    assert!(trx.is_rolled_back());
    assert!(matches!(
        block_on(trx.select_from("wizard").select_all().execute()),
        Err(Error::TransactionAborted)
    ));
}

fn collect(mut stream: impl Stream<Item = Result<Row>> + Unpin) -> Vec<Result<Row>> {
    let mut items = Vec::new();
    while let Some(item) = block_on(poll_fn(|cx| Pin::new(&mut stream).poll_next(cx))) {
        items.push(item);
    }
    items
}

#[test]
fn a_stream_yields_rows_one_at_a_time_and_releases_its_connection() {
    let (db, events) = fixture();
    let stream = db.select_from("wizard").select_all().stream(2);
    let items = collect(Box::pin(stream));
    let numbers: Vec<i64> = items
        .iter()
        .map(|item| item.as_ref().unwrap().get("n").unwrap())
        .collect();
    assert_eq!(numbers, [1, 2, 3, 4, 5]);
    assert_eq!(
        events.take(),
        ["acquire", r#"stream select * from "wizard" 2"#, "release", "drop"]
    );
}

#[test]
fn stream_as_decodes_each_row_and_a_decode_error_ends_the_stream() {
    let (db, _events) = fixture();
    let items = block_on(async {
        let mut stream = Box::pin(db.select_from("wizard").select_all().stream_as::<Number>(10));
        let mut items = Vec::new();
        while let Some(item) = poll_fn(|cx| stream.as_mut().poll_next(cx)).await {
            items.push(item);
        }
        items
    });
    assert_eq!(items.iter().filter_map(|item| item.as_ref().ok()).count(), 5);

    let mut stream = Box::pin(db.select_from("wizard").select_all().stream_as::<Name>(10));
    let first = block_on(poll_fn(|cx| stream.as_mut().poll_next(cx)));
    assert!(matches!(first, Some(Err(Error::Decode { .. }))));
    assert!(block_on(poll_fn(|cx| stream.as_mut().poll_next(cx))).is_none());
}

#[test]
fn a_decode_error_drains_the_rest_of_the_result_and_releases_the_connection() {
    let (db, events) = fixture();
    // Two rows remain in the driver's stream after the first chunk.
    let mut stream = Box::pin(db.select_from("wizard").select_all().stream_as::<Name>(2));
    let first = block_on(poll_fn(|cx| stream.as_mut().poll_next(cx)));
    assert!(matches!(first, Some(Err(Error::Decode { .. }))));
    assert_eq!(events.take(), ["acquire", r#"stream select * from "wizard" 2"#]);
    // The stream is still alive: the next poll finishes the query and gives the connection back.
    assert!(block_on(poll_fn(|cx| stream.as_mut().poll_next(cx))).is_none());
    assert_eq!(events.take(), ["release", "drop"]);
}

#[test]
fn a_decode_error_leaves_the_transaction_usable() {
    let (db, events) = fixture();
    let trx = block_on(db.start_transaction().execute()).unwrap();
    let mut stream = Box::pin(trx.select_from("wizard").select_all().stream_as::<Name>(2));
    let first = block_on(poll_fn(|cx| stream.as_mut().poll_next(cx)));
    assert!(matches!(first, Some(Err(Error::Decode { .. }))));
    assert!(block_on(poll_fn(|cx| stream.as_mut().poll_next(cx))).is_none());
    block_on(trx.delete_from("spell").execute()).unwrap();
    block_on(trx.commit()).unwrap();
    let events = events.take();
    assert!(events.iter().any(|event| event == "commit"));
    assert!(!events.iter().any(|event| event.starts_with("abort")));
}

#[test]
fn a_query_that_does_not_compile_yields_its_error_once() {
    let (db, events) = fixture();
    let items = collect(Box::pin(db.select_from("wizard").stream(10)));
    assert!(matches!(items.as_slice(), [Err(Error::EmptySelection { .. })]));
    assert!(events.take().is_empty());
}

#[test]
fn a_stream_dropped_before_its_end_aborts_the_query() {
    let (db, events) = fixture();
    {
        let mut stream = Box::pin(db.select_from("hang").select_all().stream(2));
        let first = block_on(poll_fn(|cx| stream.as_mut().poll_next(cx)));
        assert!(matches!(first, Some(Ok(_))));
    }
    assert_eq!(
        events.take(),
        [
            "acquire",
            r#"stream select * from "hang" 2"#,
            "abort CancelQuery",
            "drop"
        ]
    );
}

#[test]
fn a_stream_in_a_transaction_holds_the_connection_until_it_ends() {
    let (db, events) = fixture();
    let trx = block_on(db.start_transaction().execute()).unwrap();
    let mut stream = Box::pin(trx.select_from("wizard").select_all().stream(10));
    assert!(matches!(block_on(poll_fn(|cx| stream.as_mut().poll_next(cx))), Some(Ok(_))));
    let delete = trx.delete_from("spell");
    let other = delete.execute();
    let mut other = pin!(other);
    assert!(
        !poll_once(other.as_mut()),
        "the transaction's other queries wait for the stream"
    );
    while block_on(poll_fn(|cx| stream.as_mut().poll_next(cx))).is_some() {}
    block_on(async { other.as_mut().await }).unwrap();
    assert_eq!(events.take().iter().filter(|event| *event == "release").count(), 0);
}

#[test]
fn a_stream_on_a_rolled_back_transaction_yields_its_error() {
    let (db, _events) = fixture();
    let trx = block_on(db.start_transaction().execute()).unwrap();
    block_on(trx.rollback()).unwrap();
    let items = collect(Box::pin(trx.select_from("wizard").select_all().stream(10)));
    assert!(matches!(items.as_slice(), [Err(Error::TransactionAborted)]));
}
