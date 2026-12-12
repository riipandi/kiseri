//! Shared by the Kysely-parity tests: compile one builder for Postgres and SQLite and compare
//! the SQL text and the parameters with explicit expectations, as Kysely's `testSql` does.

#![allow(dead_code)]

use kiseri::dialect::postgres::PostgresDialect;
use kiseri::dialect::sqlite::SqliteDialect;
use kiseri::{CompiledQuery, Kiseri, Result, Value};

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

/// A parameter list: `params!["Harry", 1]`.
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

/// Both dialects fail with the same error.
pub(crate) fn test_error(build: impl Fn(&Kiseri) -> Result<CompiledQuery>, error: kiseri::Error) {
    for (dialect, db) in [
        ("postgres", Kiseri::new(PostgresDialect::compile_only())),
        ("sqlite", Kiseri::new(SqliteDialect::compile_only())),
    ] {
        match build(&db) {
            Ok(query) => panic!("{dialect}: expected {error:?}, compiled {:?}", query.sql),
            Err(actual) => assert_eq!(actual, error, "{dialect}"),
        }
    }
}

fn check(dialect: &str, compiled: Result<CompiledQuery>, expected: Expected) {
    let compiled = compiled.unwrap_or_else(|error| panic!("{dialect}: {error}"));
    assert_eq!(compiled.sql, expected.sql, "{dialect}: sql");
    assert_eq!(compiled.parameters, expected.parameters, "{dialect}: parameters");
}
