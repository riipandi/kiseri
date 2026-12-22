//! Shared by the Kysely-parity tests: compile one builder for Postgres and SQLite and compare
//! the SQL text and the parameters with explicit expectations, as Kysely's `testSql` does.

#![allow(dead_code)]

use std::sync::Arc;

use kiseri::dialect::{Dialect, DialectAdapter, SavepointCommand};
use kiseri::driver::{Driver, NoDriver};
use kiseri::introspection::DatabaseIntrospector;
use kiseri::query_compiler::{Clause, DefaultQueryCompiler, QueryCompiler};
use kiseri::{CompiledQuery, Kiseri, Result, Value};
use kiseri_postgres::PostgresDialect;
use kiseri_sqlite::SqliteDialect;

/// The SQL rules of MySQL, for tests that compile without a database: backticks, `?`,
/// backslash doubling, the two JSON path escapes, and the clauses MySQL cannot run.
pub(crate) struct MysqlTestCompiler;

impl DefaultQueryCompiler for MysqlTestCompiler {
    fn get_left_identifier_wrapper(&self) -> &'static str {
        "`"
    }

    fn get_right_identifier_wrapper(&self) -> &'static str {
        "`"
    }

    fn get_current_parameter_placeholder(&self, _: usize) -> String {
        "?".to_owned()
    }

    fn sanitize_string_literal(&self, value: &str) -> String {
        value.replace('\\', "\\\\").replace('\'', "''")
    }

    // The member sits between double quotes in a JSON path, and the path in a SQL string literal,
    // so each character is escaped for the path first and then for the literal.
    fn sanitize_json_path_member(&self, value: &str) -> String {
        let mut sanitized = String::with_capacity(value.len());
        for c in value.chars() {
            match c {
                '\\' => sanitized.push_str("\\\\\\\\"),
                '\'' => sanitized.push_str("''"),
                '"' => sanitized.push_str("\\\\\""),
                c => sanitized.push(c),
            }
        }
        sanitized
    }

    fn get_cast_data_type(&self, data_type: &str) -> String {
        if data_type == "text" {
            "char".to_owned()
        } else {
            data_type.to_owned()
        }
    }

    fn visit_default_values(&self, sql: &mut String) {
        sql.push_str("() values ()");
    }

    fn index_using_before_on(&self) -> bool {
        true
    }

    fn get_left_explain_options_wrapper(&self) -> &'static str {
        ""
    }

    fn get_explain_option_assignment(&self) -> &'static str {
        "="
    }

    fn get_explain_options_delimiter(&self) -> &'static str {
        " "
    }

    fn get_right_explain_options_wrapper(&self) -> &'static str {
        ""
    }

    fn check_clause(&self, clause: Clause) -> Result<()> {
        match clause {
            Clause::InsertReturning
            | Clause::UpdateReturning
            | Clause::DeleteReturning
            | Clause::OnConflict
            | Clause::OnConstraint
            | Clause::FullJoin
            | Clause::FilterWhere
            | Clause::MaterializedCte
            | Clause::DistinctOn
            | Clause::MergeInto
            | Clause::BetweenSymmetric
            | Clause::InsertOrAction
            | Clause::UpdateFrom
            | Clause::Deferrable
            | Clause::CreateIndexIfNotExists
            | Clause::DropIndexIfExists
            | Clause::PartialIndex
            | Clause::WithBeforeInsert
            | Clause::KeyRowLock
            | Clause::OffsetWithoutLimit => Err(clause.unsupported_by("MySQL")),
            _ => Ok(()),
        }
    }
}

/// A dialect that compiles for MySQL and runs nothing.
pub(crate) struct MysqlTestDialect;

impl Dialect for MysqlTestDialect {
    fn create_query_compiler(&self) -> Arc<dyn QueryCompiler> {
        Arc::new(MysqlTestCompiler)
    }

    fn create_adapter(&self) -> Arc<dyn DialectAdapter> {
        SqliteDialect::compile_only().create_adapter()
    }

    fn create_introspector(&self) -> Arc<dyn DatabaseIntrospector> {
        SqliteDialect::compile_only().create_introspector()
    }

    fn create_driver(&self) -> Arc<dyn Driver> {
        Arc::new(NoDriver)
    }
}

pub(crate) fn mysql_db() -> Kiseri {
    Kiseri::new(MysqlTestDialect)
}

/// The T-SQL rules the core hooks admit, for tests that compile without a database: `[ ]`
/// quoting, `@P` placeholders, offset and fetch, `output`, no `recursive`, `delete .. from`, the
/// `;` after a merge, the portable type names, and the clauses T-SQL cannot run.
pub(crate) struct MssqlTestCompiler;

impl DefaultQueryCompiler for MssqlTestCompiler {
    fn get_left_identifier_wrapper(&self) -> &'static str {
        "["
    }

    fn get_right_identifier_wrapper(&self) -> &'static str {
        "]"
    }

    fn get_current_parameter_placeholder(&self, parameter_number: usize) -> String {
        format!("@P{parameter_number}")
    }

    fn sanitize_identifier(&self, identifier: &str) -> String {
        identifier.replace(']', "]]")
    }

    fn get_cast_data_type(&self, data_type: &str) -> String {
        if data_type == "text" {
            "nvarchar(max)".to_owned()
        } else {
            data_type.to_owned()
        }
    }

    fn get_column_data_type(&self, data_type: &str) -> String {
        match data_type {
            "boolean" => "bit".to_owned(),
            "uuid" => "uniqueidentifier".to_owned(),
            "text" | "json" => "nvarchar(max)".to_owned(),
            "timestamp" => "datetime2".to_owned(),
            "timestamptz" => "datetimeoffset".to_owned(),
            other => other.to_owned(),
        }
    }

    fn get_auto_increment(&self) -> &'static str {
        "identity"
    }

    fn paginate_with_offset_fetch(&self) -> bool {
        true
    }

    fn returning_as_output(&self) -> bool {
        true
    }

    fn recursive_keyword(&self) -> bool {
        false
    }

    fn get_delete_using_keyword(&self) -> &'static str {
        "from"
    }

    fn get_merge_terminator(&self) -> &'static str {
        ";"
    }

    fn get_add_column_keyword(&self) -> &'static str {
        "add "
    }

    fn add_columns_share_keyword(&self) -> bool {
        true
    }

    fn get_alter_column_type_keyword(&self) -> &'static str {
        ""
    }

    fn check_clause(&self, clause: Clause) -> Result<()> {
        match clause {
            Clause::OnConflict
            | Clause::InsertIgnore
            | Clause::OnDuplicateKeyUpdate
            | Clause::ReplaceInto
            | Clause::CreateTableIfNotExists
            | Clause::CreateIndexIfNotExists
            | Clause::UpdateOrderByLimit
            | Clause::DeleteOrderByLimit
            | Clause::RowLock
            | Clause::MaterializedCte
            | Clause::LateralJoin
            | Clause::DistinctOn => Err(clause.unsupported_by("SQL Server")),
            _ => Ok(()),
        }
    }
}

/// An adapter that runs no `create table if not exists` and has T-SQL's savepoint statements.
pub(crate) struct MssqlTestAdapter;

impl DialectAdapter for MssqlTestAdapter {
    fn supports_create_if_not_exists(&self) -> bool {
        false
    }

    fn savepoint_statements(&self, command: SavepointCommand) -> &'static [&'static str] {
        match command {
            SavepointCommand::Create => &["save transaction "],
            SavepointCommand::RollbackTo => &["rollback transaction ", "save transaction "],
            SavepointCommand::Release => &[],
            _ => &[],
        }
    }
}

/// A dialect that compiles for T-SQL and runs nothing.
pub(crate) struct MssqlTestDialect;

impl Dialect for MssqlTestDialect {
    fn create_query_compiler(&self) -> Arc<dyn QueryCompiler> {
        Arc::new(MssqlTestCompiler)
    }

    fn create_adapter(&self) -> Arc<dyn DialectAdapter> {
        Arc::new(MssqlTestAdapter)
    }

    fn create_introspector(&self) -> Arc<dyn DatabaseIntrospector> {
        SqliteDialect::compile_only().create_introspector()
    }

    fn create_driver(&self) -> Arc<dyn Driver> {
        Arc::new(NoDriver)
    }
}

pub(crate) fn mssql_db() -> Kiseri {
    Kiseri::new(MssqlTestDialect)
}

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

/// Compiles the builder for Postgres, SQLite, and MySQL and checks each against its expectation.
/// Kysely's MySQL expectation is the SQLite one with backticks around the identifiers (both bind
/// with `?`), so MySQL's is derived from it; a test whose MySQL SQL differs, or that MySQL
/// refuses, calls [`test_sql_without_mysql`] and has its own expectation in `mysql_compiler.rs`.
pub(crate) fn test_sql(build: impl Fn(&Kiseri) -> Result<CompiledQuery>, postgres: Expected, sqlite: Expected) {
    let mysql = Expected {
        sql: with_backticks(&sqlite.sql),
        parameters: sqlite.parameters.clone(),
    };
    test_sql_postgres(&build, postgres);
    test_sql_sqlite(&build, sqlite);
    test_sql_mysql(&build, mysql);
}

/// Like [`test_sql`], for a case MySQL cannot run or writes differently.
pub(crate) fn test_sql_without_mysql(
    build: impl Fn(&Kiseri) -> Result<CompiledQuery>,
    postgres: Expected,
    sqlite: Expected,
) {
    test_sql_postgres(&build, postgres);
    test_sql_sqlite(&build, sqlite);
}

/// For a case Kysely runs on MySQL.
pub(crate) fn test_sql_mysql(build: impl Fn(&Kiseri) -> Result<CompiledQuery>, mysql: Expected) {
    check("mysql", build(&mysql_db()), mysql);
}

/// For a case only MySQL runs: Postgres and SQLite refuse `clause`.
pub(crate) fn test_sql_mysql_only(build: impl Fn(&Kiseri) -> Result<CompiledQuery>, clause: Clause, mysql: Expected) {
    test_sql_postgres_error(&build, refused(clause));
    test_sql_sqlite_error(&build, refused(clause));
    test_sql_mysql(&build, mysql);
}

/// For a case that MySQL refuses.
pub(crate) fn test_sql_mysql_error(
    build: impl Fn(&Kiseri) -> Result<CompiledQuery>,
    expected: impl Fn(&kiseri::Error) -> bool,
) {
    match build(&mysql_db()) {
        Ok(query) => panic!("mysql: expected an error, compiled {:?}", query.sql),
        Err(actual) => assert!(expected(&actual), "mysql: unexpected error {actual:?}"),
    }
}

/// Accepts the error of a database that refuses `clause`.
pub(crate) fn refused(clause: Clause) -> impl Fn(&kiseri::Error) -> bool {
    move |error| matches!(error, kiseri::Error::UnsupportedClause { clause: name, .. } if *name == clause.name())
}

/// `sql` with each `"` outside a string literal turned into a backtick.
pub(crate) fn with_backticks(sql: &str) -> String {
    let mut in_literal = false;
    sql.chars()
        .map(|c| match c {
            '\'' => {
                in_literal = !in_literal;
                c
            }
            '"' if !in_literal => '`',
            c => c,
        })
        .collect()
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

/// Every dialect fails with an error that `expected` accepts.
pub(crate) fn test_error(build: impl Fn(&Kiseri) -> Result<CompiledQuery>, expected: impl Fn(&kiseri::Error) -> bool) {
    for (dialect, db) in [
        ("postgres", Kiseri::new(PostgresDialect::compile_only())),
        ("sqlite", Kiseri::new(SqliteDialect::compile_only())),
        ("mysql", mysql_db()),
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
