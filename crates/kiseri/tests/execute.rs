//! Running queries through the executor, over a driver that returns canned rows.

mod common;

use std::any::Any;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

use futures_core::Stream;
use kiseri::driver::{BoxFuture, BoxStream, DatabaseConnection, Driver, QueryResult, TransactionSettings};
use kiseri::{CompiledQuery, DatabaseError, DatabaseErrorKind, Error, FromRow, Kiseri, Result, Row, Value, sql};
use kiseri_postgres::PostgresDialect;
use kiseri_sqlite::SqliteDialect;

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
        // A driver that fails the query fails the stream with its first item.
        let chunks = match &self.query_error {
            Some(error) => vec![Err(error.clone())],
            None => self
                .result
                .rows
                .chunks(chunk_size)
                .map(|rows| {
                    Ok(QueryResult {
                        rows: rows.to_vec(),
                        ..QueryResult::default()
                    })
                })
                .collect(),
        };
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

struct Chunks(std::vec::IntoIter<Result<QueryResult>>);

impl Stream for Chunks {
    type Item = Result<QueryResult>;

    fn poll_next(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Poll::Ready(self.0.next())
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
                .and_where("house_id", "=", 1)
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
            block_on(db.select_from("wizard").select_all().and_where("id", "=", 1).execute()).unwrap();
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
                .and_where("id", "=", sql::val(7))
                .execute(),
        )
        .unwrap();
        assert_eq!(log.executed.lock().unwrap()[0].1, [Value::I64(7)]);
    }
}

/// `Expression::execute` and `execute_as`: a raw statement through the same executor.
mod raw_statements {
    use kiseri::plugin::CamelCase;

    use super::*;

    const VIEW: &str = r#"create view "gryffindor" as select * from "wizard" where "house_id" = 1"#;

    #[test]
    fn a_raw_statement_is_sent_as_written_in_each_dialect() {
        for (db, log) in both(with_rows(vec![])) {
            let rows = block_on(sql::raw(VIEW).execute(&db)).unwrap();
            assert!(rows.is_empty());
            assert_eq!(*log.executed.lock().unwrap(), [(VIEW.to_owned(), vec![])]);
            assert_eq!(
                (log.acquired.load(Ordering::SeqCst), log.released.load(Ordering::SeqCst)),
                (1, 1)
            );
        }
    }

    #[test]
    fn a_bound_value_follows_the_dialect() {
        let statement = || sql::join([sql::raw("select"), sql::val(7), sql::raw("as"), sql::id("n")], sql::raw(" "));
        let sqls: Vec<_> = both(with_rows(vec![]))
            .into_iter()
            .map(|(db, log)| {
                block_on(statement().execute(&db)).unwrap();
                log.executed.lock().unwrap()[0].clone()
            })
            .collect();
        assert_eq!(
            sqls,
            [
                (r#"select $1 as "n""#.to_owned(), vec![Value::I64(7)]),
                (r#"select ? as "n""#.to_owned(), vec![Value::I64(7)]),
            ]
        );
    }

    #[test]
    fn identifiers_are_quoted_and_text_is_not_interpreted() {
        for (db, log) in both(with_rows(vec![])) {
            let statement = sql::join(
                [sql::raw("drop view if exists"), sql::table("hogwarts.gryffindor")],
                sql::raw(" "),
            );
            block_on(statement.execute(&db)).unwrap();
            assert_eq!(
                log.executed.lock().unwrap()[0].0,
                r#"drop view if exists "hogwarts"."gryffindor""#
            );
        }
    }

    #[test]
    fn a_hostile_name_or_value_stays_one_identifier_or_one_parameter() {
        let hostile = "x\"; drop table wizard; --";
        let statement = || {
            sql::join(
                [
                    sql::raw("select"),
                    sql::val(hostile),
                    sql::raw("from"),
                    sql::id(hostile),
                ],
                sql::raw(" "),
            )
        };
        let sqls: Vec<_> = both(with_rows(vec![]))
            .into_iter()
            .map(|(db, log)| {
                block_on(statement().execute(&db)).unwrap();
                log.executed.lock().unwrap()[0].clone()
            })
            .collect();
        let quoted = r#""x""; drop table wizard; --""#;
        assert_eq!(
            sqls,
            [
                (format!("select $1 from {quoted}"), vec![Value::from(hostile)]),
                (format!("select ? from {quoted}"), vec![Value::from(hostile)]),
            ]
        );
    }

    #[test]
    fn execute_as_decodes_each_row() {
        for (db, _) in both(with_rows(wizards())) {
            let found: Vec<Wizard> = block_on(sql::raw("select * from wizard").execute_as(&db)).unwrap();
            assert_eq!(found.len(), 3);
            assert_eq!(found[2].first_name, "Luna");
            let rows = block_on(sql::raw("select * from wizard").execute(&db)).unwrap();
            assert_eq!(rows, wizards());
        }
    }

    #[test]
    fn a_decode_error_names_the_column() {
        let row = Row::new(["id"].map(String::from).to_vec().into(), vec![Value::I64(1)]);
        for (db, _) in both(with_rows(vec![row])) {
            let result = block_on(sql::raw("select 1 as id").execute_as::<Wizard>(&db));
            assert!(matches!(result, Err(Error::ColumnNotFound { column }) if column == "first_name"));
        }
    }

    #[test]
    fn a_compile_only_dialect_has_no_driver() {
        for db in [
            Kiseri::new(PostgresDialect::compile_only()),
            Kiseri::new(SqliteDialect::compile_only()),
        ] {
            assert!(matches!(block_on(sql::raw(VIEW).execute(&db)), Err(Error::NoDriver)));
            assert!(matches!(block_on(sql::raw(VIEW).execute_as::<Row>(&db)), Err(Error::NoDriver)));
        }
    }

    #[test]
    fn an_input_error_returns_before_the_driver_is_used() {
        for (db, log) in both(with_rows(vec![])) {
            let statement = sql::join([sql::raw("select"), sql::ref_("")], sql::raw(" "));
            let result = block_on(statement.execute(&db));
            assert!(matches!(result, Err(Error::InvalidReference { .. })));
            assert_eq!(log.acquired.load(Ordering::SeqCst), 0);
        }
    }

    #[test]
    fn an_expression_that_is_not_raw_runs_as_its_own_text() {
        for (db, log) in both(with_rows(vec![])) {
            block_on(sql::id("wizard").execute(&db)).unwrap();
            assert_eq!(log.executed.lock().unwrap()[0].0, r#""wizard""#);
        }
    }

    #[test]
    fn the_plugins_of_the_instance_rewrite_the_statement_and_its_rows() {
        let (driver, log) = test_driver(with_rows(wizards()));
        let db = Kiseri::new(SqliteDialect::new(driver)).with_plugin(CamelCase::new());
        let statement = sql::join([sql::raw("select * from"), sql::table("spellBook")], sql::raw(" "));
        let rows = block_on(statement.execute(&db)).unwrap();
        assert_eq!(log.executed.lock().unwrap()[0].0, r#"select * from "spell_book""#);
        assert_eq!(rows[0].columns(), ["id", "firstName", "houseId"]);
    }

    #[test]
    fn execute_result_returns_the_rows_and_the_counts_in_each_dialect() {
        let counted = QueryResult {
            rows: wizards(),
            num_affected_rows: Some(3),
            insert_id: Some(12),
        };
        for (db, log) in both(counted) {
            let result = block_on(sql::raw("update wizard set house_id = 1").execute_result(&db)).unwrap();
            assert_eq!(result.rows, wizards());
            assert_eq!((result.num_affected_rows, result.insert_id), (Some(3), Some(12)));
            assert_eq!(log.executed.lock().unwrap()[0].0, "update wizard set house_id = 1");
        }
    }

    #[test]
    fn execute_result_leaves_the_counts_empty_when_the_driver_reports_none() {
        for (db, _) in both(with_rows(vec![])) {
            let result = block_on(sql::raw(VIEW).execute_result(&db)).unwrap();
            assert!(result.rows.is_empty());
            assert_eq!((result.num_affected_rows, result.insert_id), (None, None));
        }
    }

    #[test]
    fn execute_result_runs_the_plugins_over_the_rows_and_keeps_the_counts() {
        let (driver, _) = test_driver(QueryResult {
            rows: wizards(),
            num_affected_rows: Some(3),
            insert_id: None,
        });
        let db = Kiseri::new(SqliteDialect::new(driver)).with_plugin(CamelCase::new());
        let result = block_on(sql::raw("select * from wizard").execute_result(&db)).unwrap();
        assert_eq!(result.rows[0].columns(), ["id", "firstName", "houseId"]);
        assert_eq!(result.num_affected_rows, Some(3));
    }

    #[test]
    fn execute_result_fails_like_execute() {
        let db = Kiseri::new(SqliteDialect::compile_only());
        assert!(matches!(block_on(sql::raw(VIEW).execute_result(&db)), Err(Error::NoDriver)));
        let (db, log) = both(with_rows(vec![])).remove(0);
        let statement = sql::join([sql::raw("select"), sql::ref_("")], sql::raw(" "));
        assert!(matches!(
            block_on(statement.execute_result(&db)),
            Err(Error::InvalidReference { .. })
        ));
        assert_eq!(log.acquired.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn execute_futures_are_send() {
        fn assert_send<T: Send>(_: &T) {}
        let db = Kiseri::new(SqliteDialect::compile_only());
        assert_send(&sql::raw(VIEW).execute(&db));
        assert_send(&sql::raw(VIEW).execute_as::<Row>(&db));
        assert_send(&sql::raw(VIEW).execute_result(&db));
    }
}

/// Plugins on the executor: the result side of a query, a stream chunk, and a transaction.
mod plugins {
    use std::future::poll_fn;

    use futures_core::Stream;
    use kiseri::operation_node::RootNode;
    use kiseri::plugin::{CamelCase, Plugin};
    use kiseri::{QueryId, Row};

    use super::*;

    /// Appends its tag to every column name of a result and remembers the ids it saw.
    struct Tag {
        tag: &'static str,
        seen: Arc<Mutex<Vec<(&'static str, QueryId)>>>,
    }

    impl Plugin for Tag {
        fn transform_query(&self, query_id: QueryId, node: RootNode) -> RootNode {
            self.seen.lock().unwrap().push(("query", query_id));
            node
        }

        fn transform_result(&self, query_id: QueryId, mut result: QueryResult) -> QueryResult {
            self.seen.lock().unwrap().push(("result", query_id));
            result.rows = result
                .rows
                .into_iter()
                .map(|row| {
                    let columns: Arc<[String]> = row.columns().iter().map(|c| format!("{c}{}", self.tag)).collect();
                    Row::new(columns, row.values().to_vec())
                })
                .collect();
            result
        }
    }

    fn sqlite(rows: Vec<Row>) -> (Kiseri, Arc<Log>) {
        let (driver, log) = test_driver(with_rows(rows));
        (Kiseri::new(SqliteDialect::new(driver)), log)
    }

    #[test]
    fn camel_case_renames_the_columns_of_a_result_and_snake_cases_the_query() {
        let (db, log) = sqlite(wizards());
        let db = db.with_plugin(CamelCase::new());
        let rows = block_on(db.select_from("wizard").select("firstName").execute()).unwrap();
        assert_eq!(log.executed.lock().unwrap()[0].0, r#"select "first_name" from "wizard""#);
        assert_eq!(rows[0].columns(), ["id", "firstName", "houseId"]);
        assert_eq!(rows[0].get::<String>("firstName").unwrap(), "Harry");
        assert_eq!(rows[1].columns(), rows[0].columns());
    }

    #[test]
    fn a_plugin_sees_one_query_id_on_both_sides() {
        let (db, _) = sqlite(wizards());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let db = db.with_plugin(Tag {
            tag: "",
            seen: Arc::clone(&seen),
        });
        let query = db.select_from("wizard").select_all();
        block_on(query.execute()).unwrap();
        let id = query.compile().unwrap().query_id;
        let seen = seen.lock().unwrap();
        // `compile()` ran once inside `execute` and once above, with the builder's own id each time.
        assert_eq!(*seen, [("query", id), ("result", id), ("query", id)]);
    }

    #[test]
    fn results_pass_through_the_plugins_in_registration_order() {
        let (db, _) = sqlite(wizards());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let db = db
            .with_plugin(Tag {
                tag: "_a",
                seen: Arc::clone(&seen),
            })
            .with_plugin(Tag {
                tag: "_b",
                seen: Arc::clone(&seen),
            });
        let rows = block_on(db.select_from("wizard").select_all().execute()).unwrap();
        assert_eq!(rows[0].columns(), ["id_a_b", "first_name_a_b", "house_id_a_b"]);
    }

    #[test]
    fn each_chunk_of_a_stream_is_transformed() {
        let (db, _) = sqlite(wizards());
        let db = db.with_plugin(CamelCase::new());
        let mut stream = Box::pin(db.select_from("wizard").select_all().stream(2));
        let mut names = Vec::new();
        while let Some(row) = block_on(poll_fn(|cx| stream.as_mut().poll_next(cx))) {
            names.push(row.unwrap().columns().to_vec());
        }
        assert_eq!(names.len(), 3);
        assert!(
            names
                .iter()
                .all(|columns| columns.as_slice() == ["id", "firstName", "houseId"])
        );
    }

    #[test]
    fn a_transaction_and_a_connection_keep_the_plugins() {
        let (db, log) = sqlite(wizards());
        let db = db.with_plugin(CamelCase::new());
        let rows = block_on(
            db.transaction()
                .execute(async |trx| trx.select_from("wizardHouse").select_all().execute().await),
        )
        .unwrap();
        assert_eq!(rows[0].columns()[2], "houseId");
        let rows =
            block_on(db.connection(async |conn| conn.select_from("wizardHouse").select_all().execute().await)).unwrap();
        assert_eq!(rows[0].columns()[2], "houseId");
        let executed = log.executed.lock().unwrap();
        assert!(executed.iter().all(|(sql, _)| sql == r#"select * from "wizard_house""#));
    }

    #[test]
    fn a_schema_statement_runs_through_the_plugins() {
        let (db, log) = sqlite(vec![]);
        let db = db.with_schema("hogwarts");
        block_on(db.schema().drop_table("wizard").execute()).unwrap();
        assert_eq!(log.executed.lock().unwrap()[0].0, r#"drop table "hogwarts"."wizard""#);
    }

    #[test]
    fn the_original_instance_has_no_plugin() {
        let (db, log) = sqlite(wizards());
        let camel = db.with_plugin(CamelCase::new());
        let rows = block_on(db.select_from("wizardHouse").select_all().execute()).unwrap();
        assert_eq!(rows[0].columns()[2], "house_id");
        block_on(camel.select_from("wizardHouse").select_all().execute()).unwrap();
        let executed = log.executed.lock().unwrap();
        assert_eq!(executed[0].0, r#"select * from "wizardHouse""#);
        assert_eq!(executed[1].0, r#"select * from "wizard_house""#);
    }

    #[cfg(feature = "json")]
    mod json {
        use kiseri::plugin::ParseJsonResults;

        use super::*;

        fn pets() -> Vec<Row> {
            let columns: Arc<[String]> = ["id", "owl_info"].map(String::from).to_vec().into();
            vec![Row::new(
                columns,
                vec![
                    Value::I64(1),
                    Value::from(r#"{"owl_name":"Hedwig","spell_list":[{"spell_name":"Lumos"}]}"#),
                ],
            )]
        }

        #[test]
        fn parsed_json_text_gets_camel_case_keys_unless_asked_to_keep_them() {
            let (db, _) = sqlite(pets());
            let db = db.with_plugin(ParseJsonResults::new());
            let camel = block_on(
                db.with_plugin(CamelCase::new())
                    .select_from("wizard")
                    .select_all()
                    .execute(),
            )
            .unwrap();
            assert_eq!(
                camel[0].get::<Value>("owlInfo").unwrap(),
                Value::Json(serde_json::json!({"owlName": "Hedwig", "spellList": [{"spellName": "Lumos"}]}))
            );
            let kept = block_on(
                db.with_plugin(CamelCase::new().maintain_nested_object_keys(true))
                    .select_from("wizard")
                    .select_all()
                    .execute(),
            )
            .unwrap();
            assert_eq!(
                kept[0].get::<Value>("owlInfo").unwrap(),
                Value::Json(serde_json::json!({"owl_name": "Hedwig", "spell_list": [{"spell_name": "Lumos"}]}))
            );
        }

        #[test]
        fn text_that_is_not_json_stays_text() {
            let columns: Arc<[String]> = ["note"].map(String::from).to_vec().into();
            let rows = vec![
                Row::new(Arc::clone(&columns), vec![Value::from("{not json}")]),
                Row::new(Arc::clone(&columns), vec![Value::from("plain")]),
                Row::new(columns, vec![Value::from("[1, 2]")]),
            ];
            let (db, _) = sqlite(rows);
            let rows = block_on(
                db.with_plugin(ParseJsonResults::new())
                    .select_from("t")
                    .select_all()
                    .execute(),
            )
            .unwrap();
            assert_eq!(rows[0].values()[0], Value::from("{not json}"));
            assert_eq!(rows[1].values()[0], Value::from("plain"));
            assert_eq!(rows[2].values()[0], Value::Json(serde_json::json!([1, 2])));
        }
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
            block_on(db.select_from("wizard").select_all().and_where("id", "=", 1).execute()).unwrap();
        });
        assert_eq!(events.len(), 1);
        let (level, fields) = &events[0];
        assert_eq!(*level, Level::DEBUG);
        assert_eq!(fields["target"], "kiseri::query");
        assert_eq!(fields["sql"], r#"select * from "wizard" where "id" = ?"#);
        assert_eq!(fields["rows"], "3");
        assert_eq!(fields["outcome"], "ok");
        assert!(fields.contains_key("duration_ms"));
        assert!(fields["query_id"].parse::<u64>().is_ok());
        assert!(!fields.contains_key("parameters"));
    }

    #[test]
    fn parameters_are_logged_when_enabled() {
        let db = sqlite(with_rows(vec![])).log_parameters(true);
        let events = capture(|| {
            block_on(
                db.select_from("wizard")
                    .select_all()
                    .and_where("first_name", "=", "Harry")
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
            block_on(db.transaction().execute(async |trx| {
                trx.select_from("wizard")
                    .select_all()
                    .and_where("id", "=", 7)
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

    /// Reads the first row of `stream`, then drops it with the rest unread.
    fn read_one_row_and_drop(db: &Kiseri, chunk_size: usize) {
        let mut stream = Box::pin(db.select_from("wizard").select_all().stream(chunk_size));
        assert!(block_on(poll_fn(|cx| stream.as_mut().poll_next(cx))).unwrap().is_ok());
    }

    #[test]
    fn a_stream_dropped_before_its_end_logs_one_cancelled_event_with_the_rows_read() {
        let db = sqlite(with_rows(wizards()));
        let events = capture(|| read_one_row_and_drop(&db, 2));
        assert_eq!(events.len(), 1);
        let (level, fields) = &events[0];
        assert_eq!(*level, Level::DEBUG);
        assert_eq!(fields["outcome"], "cancelled");
        assert_eq!(fields["rows"], "2", "the chunk the driver gave up before the drop");
        assert_eq!(fields["sql"], r#"select * from "wizard""#);
        assert!(fields["duration_ms"].parse::<f64>().unwrap() >= 0.0);
    }

    #[test]
    fn a_stream_dropped_before_its_first_poll_logs_nothing() {
        let db = sqlite(with_rows(wizards()));
        let events = capture(|| drop(db.select_from("wizard").select_all().stream(2)));
        assert!(events.is_empty());
    }

    #[test]
    fn a_stream_that_ends_logs_one_event_even_when_dropped_afterwards() {
        let db = sqlite(with_rows(wizards()));
        let events = capture(|| {
            let mut stream = Box::pin(db.select_from("wizard").select_all().stream(2));
            while block_on(poll_fn(|cx| stream.as_mut().poll_next(cx))).is_some() {}
            drop(stream);
        });
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].1["outcome"], "ok");
    }

    #[test]
    fn a_failing_stream_logs_one_error_event_whether_or_not_the_error_is_read() {
        let (mut failing, _) = test_driver(QueryResult::default());
        failing.query_error = Some(Error::Database(Arc::new(Violation)));
        let db = Kiseri::new(SqliteDialect::new(failing));
        let events = capture(|| {
            let mut stream = Box::pin(db.select_from("wizard").select_all().stream(2));
            assert!(block_on(poll_fn(|cx| stream.as_mut().poll_next(cx))).unwrap().is_err());
            assert!(block_on(poll_fn(|cx| stream.as_mut().poll_next(cx))).is_none());
        });
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].0, Level::ERROR);
        assert_eq!(events[0].1["outcome"], "unique_violation");

        // The consumer takes the error and drops the stream at once.
        let events = capture(|| {
            let mut stream = Box::pin(db.select_from("wizard").select_all().stream(2));
            assert!(block_on(poll_fn(|cx| stream.as_mut().poll_next(cx))).unwrap().is_err());
            drop(stream);
        });
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].1["outcome"], "unique_violation");
    }
}
