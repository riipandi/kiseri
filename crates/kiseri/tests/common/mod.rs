//! Shared by the Kysely-parity tests: compile one builder for Postgres and SQLite and compare
//! the SQL text and the parameters with explicit expectations, as Kysely's `testSql` does.

#![allow(dead_code)]

use kiseri::{CompiledQuery, Kiseri, Result, Value};
use kiseri_postgres::PostgresDialect;
use kiseri_sqlite::SqliteDialect;

/// The SQL and parameters one dialect must produce.
pub(crate) struct Expected {
    sql: String,
    parameters: Vec<Value>,
}

/// An expectation; write placeholders as the dialect does (`$1` for Postgres, `?` for SQLite).
pub(crate) fn expected(sql: impl AsRef<str>, parameters: Vec<Value>) -> Expected {
    Expected {
        sql: sql.as_ref().to_owned(),
        parameters,
    }
}

/// Joins the parts of a long statement with single spaces, as Kysely's array form does.
pub(crate) fn lines(parts: &[&str]) -> String {
    parts.join(" ")
}

/// The template as each dialect writes it: `@1` is `$1` or `?`.
pub(crate) fn dialects(template: &str) -> (String, String) {
    let mut postgres = template.to_owned();
    let mut sqlite = template.to_owned();
    for n in 1..=9 {
        postgres = postgres.replace(&format!("@{n}"), &format!("${n}"));
        sqlite = sqlite.replace(&format!("@{n}"), "?");
    }
    (postgres, sqlite)
}

/// A parameter list: `params!["Harry", 1]`.
#[allow(unused_macros)]
macro_rules! params {
    ($($value:expr),* $(,)?) => {
        vec![$(::kiseri::Value::from($value)),*]
    };
}

/// Compiles the builder for both dialects and checks each against its expectation.
pub(crate) fn test_sql(build: impl Fn(&Kiseri) -> Result<CompiledQuery>, postgres: Expected, sqlite: Expected) {
    test_sql_postgres(&build, postgres);
    test_sql_sqlite(&build, sqlite);
}

/// For a case Kysely runs on Postgres only.
pub(crate) fn test_sql_postgres(build: impl Fn(&Kiseri) -> Result<CompiledQuery>, postgres: Expected) {
    check("postgres", build(&Kiseri::new(PostgresDialect::compile_only())), postgres);
}

/// For a case Kysely runs on SQLite only.
pub(crate) fn test_sql_sqlite(build: impl Fn(&Kiseri) -> Result<CompiledQuery>, sqlite: Expected) {
    check("sqlite", build(&Kiseri::new(SqliteDialect::compile_only())), sqlite);
}

/// For a case that SQLite refuses and Kysely runs on Postgres only.
pub(crate) fn test_sql_sqlite_error(
    build: impl Fn(&Kiseri) -> Result<CompiledQuery>,
    expected: impl Fn(&kiseri::Error) -> bool,
) {
    match build(&Kiseri::new(SqliteDialect::compile_only())) {
        Ok(query) => panic!("sqlite: expected an error, compiled {:?}", query.sql),
        Err(actual) => assert!(expected(&actual), "sqlite: unexpected error {actual:?}"),
    }
}

/// For a case that Postgres refuses and Kysely runs on SQLite only.
pub(crate) fn test_sql_postgres_error(
    build: impl Fn(&Kiseri) -> Result<CompiledQuery>,
    expected: impl Fn(&kiseri::Error) -> bool,
) {
    match build(&Kiseri::new(PostgresDialect::compile_only())) {
        Ok(query) => panic!("postgres: expected an error, compiled {:?}", query.sql),
        Err(actual) => assert!(expected(&actual), "postgres: unexpected error {actual:?}"),
    }
}

/// Both dialects fail with an error that `expected` accepts.
pub(crate) fn test_error(build: impl Fn(&Kiseri) -> Result<CompiledQuery>, expected: impl Fn(&kiseri::Error) -> bool) {
    for (dialect, db) in [
        ("postgres", Kiseri::new(PostgresDialect::compile_only())),
        ("sqlite", Kiseri::new(SqliteDialect::compile_only())),
    ] {
        match build(&db) {
            Ok(query) => panic!("{dialect}: expected an error, compiled {:?}", query.sql),
            Err(actual) => assert!(expected(&actual), "{dialect}: unexpected error {actual:?}"),
        }
    }
}

fn check(dialect: &str, compiled: Result<CompiledQuery>, expected: Expected) {
    let compiled = compiled.unwrap_or_else(|error| panic!("{dialect}: {error}"));
    assert_eq!(compiled.sql, expected.sql, "{dialect}: sql");
    assert_eq!(compiled.parameters, expected.parameters, "{dialect}: parameters");
}

/// Runs a future to completion on the current thread. The test driver's futures never wait, so a
/// parked-thread waker is enough and the tests need no async runtime.
pub(crate) fn block_on<T>(future: impl std::future::Future<Output = T>) -> T {
    use std::sync::Arc;
    use std::task::{Context, Poll, Wake, Waker};
    use std::thread::{self, Thread};

    struct Unpark(Thread);
    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }

    let waker = Waker::from(Arc::new(Unpark(thread::current())));
    let mut context = Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(value) => return value,
            Poll::Pending => thread::park(),
        }
    }
}
