//! Running queries through the executor, over a driver that returns canned rows.

mod common;

use std::any::Any;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

use futures_core::Stream;
use kiseri::dialect::postgres::PostgresDialect;
use kiseri::dialect::sqlite::SqliteDialect;
use kiseri::driver::{BoxFuture, BoxStream, DatabaseConnection, Driver, QueryResult, TransactionSettings};
use kiseri::{CompiledQuery, DatabaseError, DatabaseErrorKind, Error, FromRow, Kiseri, Result, Row, Value, sql};

use common::block_on;

/// What the test driver saw, shared with the test.
#[derive(Default)]
struct Log {
    executed: Mutex<Vec<(String, Vec<Value>)>>,
    acquired: AtomicUsize,
    released: AtomicUsize,
}

/// A driver whose connections return `result`, or fail with `error`.
struct TestDriver {
    log: Arc<Log>,
    result: QueryResult,
    acquire_error: Option<Error>,
    query_error: Option<Error>,
}

struct TestConnection {
    log: Arc<Log>,
    result: QueryResult,
    query_error: Option<Error>,
}

impl Driver for TestDriver {
    fn acquire_connection(&self) -> BoxFuture<'_, Result<Box<dyn DatabaseConnection>>> {
        Box::pin(async {
            if let Some(error) = &self.acquire_error {
                return Err(error.clone());
            }
            self.log.acquired.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(TestConnection {
                log: Arc::clone(&self.log),
                result: self.result.clone(),
                query_error: self.query_error.clone(),
            }) as Box<dyn DatabaseConnection>)
        })
    }

    fn release_connection(&self, _connection: Box<dyn DatabaseConnection>) -> BoxFuture<'_, Result<()>> {
        Box::pin(async {
            self.log.released.fetch_add(1, Ordering::SeqCst);
            Ok(())
        })
    }
}

impl DatabaseConnection for TestConnection {
    fn execute_query<'a>(&'a mut self, query: &'a CompiledQuery) -> BoxFuture<'a, Result<QueryResult>> {
        Box::pin(async move {
            self.log
                .executed
                .lock()
                .unwrap()
                .push((query.sql.clone(), query.parameters.clone()));
            match &self.query_error {
                Some(error) => Err(error.clone()),
                None => Ok(self.result.clone()),
            }
        })
    }

    fn stream_query<'a>(
        &'a mut self,
        _query: &'a CompiledQuery,
        chunk_size: usize,
    ) -> BoxStream<'a, Result<QueryResult>> {
        let chunks = self
            .result
            .rows
            .chunks(chunk_size)
            .map(|rows| QueryResult {
                rows: rows.to_vec(),
                ..QueryResult::default()
            })
            .collect::<Vec<_>>();
        Box::pin(Chunks(chunks.into_iter()))
    }

    fn begin_transaction(&mut self, _: TransactionSettings) -> BoxFuture<'_, Result<()>> {
        TestConnection::nothing()
    }

    fn commit_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        TestConnection::nothing()
    }

    fn rollback_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        TestConnection::nothing()
    }
}

/// The transaction commands are not under test here; see `transaction.rs`.
impl TestConnection {
    fn nothing() -> BoxFuture<'static, Result<()>> {
        Box::pin(async { Ok(()) })
    }
}

struct Chunks(std::vec::IntoIter<QueryResult>);

impl Stream for Chunks {
    type Item = Result<QueryResult>;

    fn poll_next(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Poll::Ready(self.0.next().map(Ok))
    }
}

fn wizards() -> Vec<Row> {
    let columns: Arc<[String]> = ["id", "first_name", "house_id"].map(String::from).to_vec().into();
    [(1, "Harry", 1), (2, "Hermione", 1), (3, "Luna", 4)]
        .into_iter()
        .map(|(id, name, house)| Row::new(Arc::clone(&columns), params(id, name, house)))
        .collect()
}

fn params(id: i64, name: &str, house: i64) -> Vec<Value> {
    vec![Value::from(id), Value::from(name), Value::from(house)]
}

fn test_driver(result: QueryResult) -> (TestDriver, Arc<Log>) {
    let log = Arc::new(Log::default());
    let driver = TestDriver {
        log: Arc::clone(&log),
        result,
        acquire_error: None,
        query_error: None,
    };
    (driver, log)
}

fn with_rows(rows: Vec<Row>) -> QueryResult {
    QueryResult {
        rows,
        ..QueryResult::default()
    }
}

/// One instance per dialect over the same canned result.
fn both(result: QueryResult) -> Vec<(Kiseri, Arc<Log>)> {
    let (driver, log) = test_driver(result.clone());
    let postgres = Kiseri::new(PostgresDialect::new(driver));
    let (driver, lite_log) = test_driver(result);
    vec![(postgres, log), (Kiseri::new(SqliteDialect::new(driver)), lite_log)]
}

#[derive(Debug, PartialEq)]
struct Wizard {
    id: i64,
    first_name: String,
    house_id: i32,
}

impl FromRow for Wizard {
    fn from_row(row: &Row) -> Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            first_name: row.get("first_name")?,
            house_id: row.get("house_id")?,
        })
    }
}

#[test]
fn execute_returns_every_row_and_runs_the_compiled_query() {
    for (db, log) in both(with_rows(wizards())) {
        let rows = block_on(
            db.select_from("wizard")
                .select_all()
                .where_("house_id", "=", 1)
                .execute(),
        )
        .unwrap();
        assert_eq!(rows, wizards());
        let executed = log.executed.lock().unwrap();
        assert_eq!(executed.len(), 1);
        assert_eq!(executed[0].1, [Value::I64(1)]);
        assert!(
            executed[0]
                .0
                .starts_with(r#"select * from "wizard" where "house_id" = "#)
        );
        assert_eq!(
            (log.acquired.load(Ordering::SeqCst), log.released.load(Ordering::SeqCst)),
            (1, 1)
        );
    }
}

#[test]
fn the_sql_follows_the_dialect() {
    let sqls: Vec<_> = both(with_rows(vec![]))
        .into_iter()
        .map(|(db, log)| {
            block_on(db.select_from("wizard").select_all().where_("id", "=", 1).execute()).unwrap();
            log.executed.lock().unwrap()[0].0.clone()
        })
        .collect();
    assert_eq!(
        sqls,
        [
            r#"select * from "wizard" where "id" = $1"#,
            r#"select * from "wizard" where "id" = ?"#
        ]
    );
}

#[test]
fn execute_take_first_returns_the_first_row_or_none() {
    for (db, _) in both(with_rows(wizards())) {
        let first = block_on(db.select_from("wizard").select_all().execute_take_first()).unwrap();
        assert_eq!(first, wizards().into_iter().next());
    }
    for (db, _) in both(with_rows(vec![])) {
        assert!(
            block_on(db.select_from("wizard").select_all().execute_take_first())
                .unwrap()
                .is_none()
        );
    }
}

#[test]
fn execute_take_first_or_throw_returns_no_result_for_no_row() {
    for (db, _) in both(with_rows(wizards())) {
        let row = block_on(db.select_from("wizard").select_all().execute_take_first_or_throw()).unwrap();
        assert_eq!(row.get::<String>("first_name").unwrap(), "Harry");
    }
    for (db, _) in both(with_rows(vec![])) {
        let result = block_on(db.select_from("wizard").select_all().execute_take_first_or_throw());
        assert!(matches!(result, Err(Error::NoResult)));
    }
}

#[test]
fn execute_as_decodes_each_row() {
    for (db, _) in both(with_rows(wizards())) {
        let found: Vec<Wizard> = block_on(db.select_from("wizard").select_all().execute_as()).unwrap();
        assert_eq!(found.len(), 3);
        assert_eq!(
            found[2],
            Wizard {
                id: 3,
                first_name: "Luna".into(),
                house_id: 4
            }
        );
        let rows: Vec<Row> = block_on(db.select_from("wizard").select_all().execute_as()).unwrap();
        assert_eq!(rows, wizards());
    }
}

#[test]
fn execute_take_first_as_and_or_throw_as_decode_one_row() {
    for (db, _) in both(with_rows(wizards())) {
        let query = db.select_from("wizard").select_all();
        let first: Option<Wizard> = block_on(query.execute_take_first_as()).unwrap();
        assert_eq!(first.unwrap().first_name, "Harry");
        let first: Wizard = block_on(query.execute_take_first_or_throw_as()).unwrap();
        assert_eq!(first.id, 1);
    }
    for (db, _) in both(with_rows(vec![])) {
        let query = db.select_from("wizard").select_all();
        assert!(block_on(query.execute_take_first_as::<Wizard>()).unwrap().is_none());
        assert!(matches!(
            block_on(query.execute_take_first_or_throw_as::<Wizard>()),
            Err(Error::NoResult)
        ));
    }
}

#[test]
fn a_decode_error_names_the_column() {
    let columns: Arc<[String]> = ["id", "first_name", "house_id"].map(String::from).to_vec().into();
    let row = Row::new(columns, params(1, "Harry", 3_000_000_000));
    for (db, _) in both(with_rows(vec![row])) {
        let result = block_on(db.select_from("wizard").select_all().execute_as::<Wizard>());
        assert!(matches!(
            result,
            Err(Error::Decode { column, message }) if column == "house_id" && message.contains("out of range for i32")
        ));
    }
}

#[test]
fn a_missing_column_is_reported() {
    let row = Row::new(["id"].map(String::from).to_vec().into(), vec![Value::I64(1)]);
    for (db, _) in both(with_rows(vec![row])) {
        let result = block_on(db.select_from("wizard").select_all().execute_as::<Wizard>());
        assert!(matches!(result, Err(Error::ColumnNotFound { column }) if column == "first_name"));
    }
}

#[test]
fn writes_with_returning_return_rows_from_execute() {
    for (db, log) in both(with_rows(wizards())) {
        let rows = block_on(
            db.insert_into("wizard")
                .values([("first_name", "Luna".into())])
                .returning("id")
                .execute(),
        )
        .unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(
            block_on(db.update_table("wizard").set("house_id", 2).returning_all().execute())
                .unwrap()
                .len(),
            3
        );
        assert!(
            block_on(db.delete_from("wizard").returning("id").execute_take_first())
                .unwrap()
                .is_some()
        );
        assert_eq!(log.executed.lock().unwrap().len(), 3);
    }
}

#[test]
fn execute_result_summarizes_each_write() {
    let result = QueryResult {
        rows: wizards(),
        num_affected_rows: Some(3),
        insert_id: Some(42),
    };
    for (db, _) in both(result) {
        let inserted = block_on(db.insert_into("wizard").default_values().execute_result()).unwrap();
        assert_eq!(inserted.insert_id, Some(42));
        assert_eq!(inserted.num_inserted_or_updated_rows, Some(3));
        let updated = block_on(db.update_table("wizard").set("house_id", 2).execute_result()).unwrap();
        assert_eq!(updated.num_updated_rows, 3);
        let deleted = block_on(db.delete_from("wizard").execute_result()).unwrap();
        assert_eq!(deleted.num_deleted_rows, 3);
    }
}

#[test]
fn execute_result_reports_zero_when_the_driver_cannot_count() {
    for (db, _) in both(QueryResult::default()) {
        assert_eq!(
            block_on(db.update_table("wizard").set("house_id", 2).execute_result())
                .unwrap()
                .num_updated_rows,
            0
        );
        assert_eq!(
            block_on(db.delete_from("wizard").execute_result())
                .unwrap()
                .num_deleted_rows,
            0
        );
        let inserted = block_on(db.insert_into("wizard").default_values().execute_result()).unwrap();
        assert_eq!((inserted.insert_id, inserted.num_inserted_or_updated_rows), (None, None));
    }
}

#[test]
fn a_compile_only_dialect_has_no_driver() {
    let postgres = Kiseri::new(PostgresDialect::compile_only());
    let sqlite = Kiseri::new(SqliteDialect::compile_only());
    for db in [postgres, sqlite] {
        assert!(matches!(
            block_on(db.select_from("wizard").select_all().execute()),
            Err(Error::NoDriver)
        ));
        assert!(matches!(
            block_on(db.select_from("wizard").select_all().execute_take_first_or_throw()),
            Err(Error::NoDriver)
        ));
        assert!(matches!(
            block_on(db.insert_into("wizard").default_values().execute_result()),
            Err(Error::NoDriver)
        ));
        assert!(matches!(
            block_on(db.update_table("wizard").set("a", 1).execute_result()),
            Err(Error::NoDriver)
        ));
        assert!(matches!(
            block_on(db.delete_from("wizard").execute_result()),
            Err(Error::NoDriver)
        ));
    }
}

#[test]
fn an_input_error_returns_before_the_driver_is_used() {
    for (db, log) in both(with_rows(wizards())) {
        let result = block_on(db.select_from("wizard").execute());
        assert!(matches!(result, Err(Error::EmptySelection { .. })));
        assert_eq!(log.acquired.load(Ordering::SeqCst), 0);
    }
}

#[test]
fn a_busy_connection_is_returned_and_nothing_is_released() {
    let (mut failing, log) = test_driver(QueryResult::default());
    failing.acquire_error = Some(Error::ConnectionBusy);
    let db = Kiseri::new(SqliteDialect::new(failing));
    assert!(matches!(
        block_on(db.select_from("wizard").select_all().execute()),
        Err(Error::ConnectionBusy)
    ));
    assert_eq!(log.released.load(Ordering::SeqCst), 0);
}

#[derive(Debug)]
struct Violation;

impl std::fmt::Display for Violation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("UNIQUE constraint failed: wizard.id")
    }
}

impl std::error::Error for Violation {}

impl DatabaseError for Violation {
    fn message(&self) -> &str {
        "UNIQUE constraint failed: wizard.id"
    }

    fn code(&self) -> Option<&str> {
        Some("2067")
    }

    fn kind(&self) -> DatabaseErrorKind {
        DatabaseErrorKind::UniqueViolation
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[test]
fn a_failed_query_still_releases_the_connection_and_keeps_its_error() {
    let (mut failing, log) = test_driver(QueryResult::default());
    failing.query_error = Some(Error::Database(Arc::new(Violation)));
    let db = Kiseri::new(SqliteDialect::new(failing));
    let error = block_on(db.insert_into("wizard").default_values().execute()).unwrap_err();
    assert_eq!(log.released.load(Ordering::SeqCst), 1);
    let Error::Database(database) = &error else {
        panic!("expected a database error, got {error:?}");
    };
    assert_eq!(database.kind(), DatabaseErrorKind::UniqueViolation);
    assert_eq!(
        (database.code(), database.constraint(), database.table()),
        (Some("2067"), None, None)
    );
    assert!(database.as_any().downcast_ref::<Violation>().is_some());
    assert_eq!(error.clone().to_string(), "database error: UNIQUE constraint failed: wizard.id");
}

#[test]
fn execute_futures_are_send() {
    fn send<T: Send>(_: &T) {}
    let (db, _) = both(QueryResult::default()).remove(0);
    let select = db.select_from("wizard").select_all();
    send(&select.execute());
    send(&select.execute_as::<Row>());
    send(&db.update_table("wizard").set("a", 1).execute_result());
}

#[test]
fn a_connection_streams_rows_in_chunks() {
    let (driver, _) = test_driver(with_rows(wizards()));
    let query = Kiseri::new(SqliteDialect::compile_only())
        .select_from("wizard")
        .select_all()
        .compile()
        .unwrap();
    block_on(async {
        let driver: &dyn Driver = &driver;
        let mut connection = driver.acquire_connection().await.unwrap();
        let mut stream = connection.stream_query(&query, 2);
        let mut sizes = Vec::new();
        while let Some(chunk) = std::future::poll_fn(|cx| stream.as_mut().poll_next(cx)).await {
            sizes.push(chunk.unwrap().rows.len());
        }
        assert_eq!(sizes, [2, 1]);
    });
}

#[test]
fn a_raw_value_helper_still_binds_through_the_executor() {
    for (db, log) in both(with_rows(vec![])) {
        block_on(
            db.select_from("wizard")
                .select_all()
                .where_("id", "=", sql::val(7))
                .execute(),
        )
        .unwrap();
        assert_eq!(log.executed.lock().unwrap()[0].1, [Value::I64(7)]);
    }
}

/// The `tracing` events, caught by a subscriber that keeps each event's fields as text.
#[cfg(feature = "tracing")]
mod logging {
    use std::collections::BTreeMap;
    use std::future::poll_fn;
    use std::sync::{Arc, Mutex};

    use futures_core::Stream;
    use tracing::field::{Field, Visit};
    use tracing::span::{Attributes, Id, Record};
    use tracing::{Dispatch, Event, Level, Metadata, Subscriber};

    use super::*;

    type Fields = BTreeMap<String, String>;

    #[derive(Default)]
    struct Capture(Arc<Mutex<Vec<(Level, Fields)>>>);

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
            let mut fields = Fields::new();
            event.record(&mut Collect(&mut fields));
            fields.insert("target".into(), event.metadata().target().into());
            self.0.lock().unwrap().push((*event.metadata().level(), fields));
        }

        fn enter(&self, _: &Id) {}

        fn exit(&self, _: &Id) {}
    }

    /// Runs `body` with a capturing subscriber and returns the events it caused.
    fn capture(body: impl FnOnce()) -> Vec<(Level, Fields)> {
        let events = Arc::new(Mutex::new(Vec::new()));
        tracing::dispatcher::with_default(&Dispatch::new(Capture(Arc::clone(&events))), body);
        events.lock().unwrap().clone()
    }

    fn sqlite(result: QueryResult) -> Kiseri {
        Kiseri::new(SqliteDialect::new(test_driver(result).0))
    }

    #[test]
    fn a_query_logs_its_sql_rows_and_outcome_but_not_its_parameters() {
        let db = sqlite(with_rows(wizards()));
        let events = capture(|| {
            block_on(db.select_from("wizard").select_all().where_("id", "=", 1).execute()).unwrap();
        });
        assert_eq!(events.len(), 1);
        let (level, fields) = &events[0];
        assert_eq!(*level, Level::DEBUG);
        assert_eq!(fields["target"], "kiseri::query");
        assert_eq!(fields["sql"], r#"select * from "wizard" where "id" = ?"#);
        assert_eq!(fields["rows"], "3");
        assert_eq!(fields["outcome"], "ok");
        assert!(fields.contains_key("duration_ms") && fields.contains_key("query_id"));
        assert!(!fields.contains_key("parameters"));
    }

    #[test]
    fn parameters_are_logged_when_enabled() {
        let db = sqlite(with_rows(vec![])).log_parameters(true);
        let events = capture(|| {
            block_on(
                db.select_from("wizard")
                    .select_all()
                    .where_("first_name", "=", "Harry")
                    .execute(),
            )
            .unwrap();
        });
        assert_eq!(events[0].1["parameters"], r#"[Text("Harry")]"#);
    }

    #[test]
    fn a_transaction_keeps_the_setting() {
        let db = sqlite(with_rows(vec![])).log_parameters(true);
        let events = capture(|| {
            block_on(db.transaction(async |trx| {
                trx.select_from("wizard")
                    .select_all()
                    .where_("id", "=", 7)
                    .execute()
                    .await?;
                Ok::<_, Error>(())
            }))
            .unwrap();
        });
        assert_eq!(events[0].1["parameters"], "[I64(7)]");
    }

    #[test]
    fn a_write_logs_the_affected_rows() {
        let db = sqlite(QueryResult {
            num_affected_rows: Some(2),
            ..QueryResult::default()
        });
        let events = capture(|| {
            block_on(db.update_table("wizard").set("house_id", 2).execute_result()).unwrap();
        });
        assert_eq!(events[0].1["affected_rows"], "2");
    }

    #[test]
    fn a_failed_query_logs_the_error_kind_at_error_level() {
        let (mut failing, _) = test_driver(QueryResult::default());
        failing.query_error = Some(Error::Database(Arc::new(Violation)));
        let db = Kiseri::new(SqliteDialect::new(failing));
        let events = capture(|| {
            assert!(block_on(db.select_from("wizard").select_all().execute()).is_err());
        });
        assert_eq!(events[0].0, Level::ERROR);
        assert_eq!(events[0].1["outcome"], "unique_violation");
        assert!(!events[0].1.values().any(|value| value.contains("UNIQUE constraint")));
    }

    #[test]
    fn a_stream_logs_one_event_with_the_total_rows() {
        let db = sqlite(with_rows(wizards()));
        let events = capture(|| {
            let mut stream = Box::pin(db.select_from("wizard").select_all().stream(2));
            let mut count = 0;
            while block_on(poll_fn(|cx| stream.as_mut().poll_next(cx))).is_some() {
                count += 1;
            }
            assert_eq!(count, 3);
        });
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].1["rows"], "3");
        assert_eq!(events[0].1["outcome"], "ok");
    }
}
