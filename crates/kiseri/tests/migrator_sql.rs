//! The SQL a migrator sends to the database, statement by statement, for SQLite and Postgres:
//! the migration table, the read of applied rows, the record of an up and of a down, and the
//! schema lookup of `status`. The expectations are exact text and parameters, so a change to how
//! the migrator builds a statement shows here.

mod common;

use std::sync::{Arc, Mutex};

use kiseri::dialect::{Dialect, DialectAdapter};
use kiseri::driver::{BoxFuture, DatabaseConnection, Driver, QueryResult, TransactionSettings};
use kiseri::introspection::{DatabaseIntrospector, DatabaseMetadataOptions, SchemaMetadata, TableMetadata};
use kiseri::migration::{Migration, Migrator};
use kiseri::query_compiler::{DefaultQueryCompiler, QueryCompiler};
use kiseri::{CompiledQuery, Kiseri, QueryCreator, Result, Row, Value};
use kiseri_postgres::PostgresDialect;
use kiseri_sqlite::SqliteDialect;

use common::block_on;

#[derive(Clone, Copy)]
enum Flavor {
    Sqlite,
    Postgres,
    /// A compiler with backtick quoting, `?` placeholders, and `char` as the cast to text.
    Backticks,
    /// T-SQL's rules: `[ ]` quoting, `@P` placeholders, `nvarchar(max)` as the cast to text,
    /// `datetime2` for `timestamp`, and an adapter with no `create table if not exists`.
    Mssql,
}

struct BackticksCompiler;

impl DefaultQueryCompiler for BackticksCompiler {
    fn get_left_identifier_wrapper(&self) -> &'static str {
        "`"
    }

    fn get_right_identifier_wrapper(&self) -> &'static str {
        "`"
    }

    fn get_current_parameter_placeholder(&self, _: usize) -> String {
        "?".to_owned()
    }

    fn get_cast_data_type(&self, data_type: &str) -> String {
        if data_type == "text" {
            "char".to_owned()
        } else {
            data_type.to_owned()
        }
    }
}

type Log = Arc<Mutex<Vec<String>>>;

struct SnapshotDialect {
    flavor: Flavor,
    log: Log,
    /// The migration table exists, with one applied row for the migration of the tests.
    applied: bool,
    schema: Option<&'static str>,
}

struct SnapshotAdapter {
    create_if_not_exists: bool,
}

impl DialectAdapter for SnapshotAdapter {
    fn supports_transactional_ddl(&self) -> bool {
        true
    }

    fn supports_create_if_not_exists(&self) -> bool {
        self.create_if_not_exists
    }
}

struct SnapshotIntrospector {
    applied: bool,
    schema: Option<&'static str>,
}

impl DatabaseIntrospector for SnapshotIntrospector {
    fn get_schemas<'a>(&'a self, _: &'a QueryCreator) -> BoxFuture<'a, Result<Vec<SchemaMetadata>>> {
        let schemas = self.schema.map(|name| SchemaMetadata { name: name.to_owned() });
        Box::pin(async move { Ok(schemas.into_iter().collect()) })
    }

    fn get_tables<'a>(
        &'a self,
        _: &'a QueryCreator,
        _: DatabaseMetadataOptions,
    ) -> BoxFuture<'a, Result<Vec<TableMetadata>>> {
        let tables = self.applied.then(|| TableMetadata {
            name: "kiseri_migration".to_owned(),
            schema: self.schema.map(str::to_owned),
            is_view: false,
            is_foreign: false,
            columns: Vec::new(),
        });
        Box::pin(async move { Ok(tables.into_iter().collect()) })
    }
}

impl Dialect for SnapshotDialect {
    fn create_query_compiler(&self) -> Arc<dyn QueryCompiler> {
        match self.flavor {
            Flavor::Sqlite => SqliteDialect::compile_only().create_query_compiler(),
            Flavor::Postgres => PostgresDialect::compile_only().create_query_compiler(),
            Flavor::Backticks => Arc::new(BackticksCompiler),
            Flavor::Mssql => Arc::new(common::MssqlTestCompiler),
        }
    }

    fn create_adapter(&self) -> Arc<dyn DialectAdapter> {
        Arc::new(SnapshotAdapter {
            create_if_not_exists: !matches!(self.flavor, Flavor::Mssql),
        })
    }

    fn create_introspector(&self) -> Arc<dyn DatabaseIntrospector> {
        Arc::new(SnapshotIntrospector {
            applied: self.applied,
            schema: self.schema,
        })
    }

    fn create_driver(&self) -> Arc<dyn Driver> {
        Arc::new(SnapshotDriver {
            log: Arc::clone(&self.log),
            applied: self.applied,
            schema: self.schema,
        })
    }
}

struct SnapshotDriver {
    log: Log,
    applied: bool,
    schema: Option<&'static str>,
}

struct SnapshotConnection {
    log: Log,
    applied: bool,
    schema: Option<&'static str>,
}

impl Driver for SnapshotDriver {
    fn acquire_connection(&self) -> BoxFuture<'_, Result<Box<dyn DatabaseConnection>>> {
        let connection = SnapshotConnection {
            log: Arc::clone(&self.log),
            applied: self.applied,
            schema: self.schema,
        };
        Box::pin(async move { Ok(Box::new(connection) as Box<dyn DatabaseConnection>) })
    }

    fn release_connection(&self, connection: Box<dyn DatabaseConnection>) -> BoxFuture<'_, Result<()>> {
        drop(connection);
        Box::pin(async { Ok(()) })
    }
}

fn row(columns: &[&str], values: Vec<Value>) -> Row {
    Row::new(columns.iter().map(|col| (*col).to_owned()).collect(), values)
}

impl DatabaseConnection for SnapshotConnection {
    fn execute_query<'a>(&'a mut self, query: &'a CompiledQuery) -> BoxFuture<'a, Result<QueryResult>> {
        self.log
            .lock()
            .unwrap()
            .push(format!("{} -- {:?}", query.sql, query.parameters));
        let mut result = QueryResult::default();
        if query.sql.contains("current_schema") {
            result
                .rows
                .push(row(&["schema"], vec![Value::Text(self.schema.unwrap().to_owned())]));
        } else if self.applied && query.sql.starts_with("select ") && query.sql.contains("checksum") {
            result.rows.push(row(
                &["name", "version", "batch", "checksum", "executed_at"],
                vec![
                    Value::Text("00000001_create_wizard_table".to_owned()),
                    Value::I64(1),
                    Value::I64(1),
                    // The checksum of the migration below.
                    Value::Text(migration().checksum().to_owned()),
                    Value::Text("2026-12-20 10:00:00".to_owned()),
                ],
            ));
        }
        Box::pin(async { Ok(result) })
    }

    fn stream_query<'a>(
        &'a mut self,
        _: &'a CompiledQuery,
        _: usize,
    ) -> kiseri::driver::BoxStream<'a, Result<QueryResult>> {
        Box::pin(Empty)
    }

    fn begin_transaction(&mut self, _: TransactionSettings) -> BoxFuture<'_, Result<()>> {
        self.log.lock().unwrap().push("begin".to_owned());
        Box::pin(async { Ok(()) })
    }

    fn commit_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        self.log.lock().unwrap().push("commit".to_owned());
        Box::pin(async { Ok(()) })
    }

    fn rollback_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        self.log.lock().unwrap().push("rollback".to_owned());
        Box::pin(async { Ok(()) })
    }
}

struct Empty;

impl futures_core::Stream for Empty {
    type Item = Result<QueryResult>;

    fn poll_next(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Self::Item>> {
        std::task::Poll::Ready(None)
    }
}

fn migration() -> Migration {
    Migration::sql(
        "00000001_create_wizard_table.sql",
        "-- +kiseri-up\ncreate table wizard (id integer);\n-- +kiseri-down\ndrop table wizard;\n",
    )
}

/// Runs `run` on a migrator over the dialect and returns what reached the connection.
fn statements(
    flavor: Flavor,
    applied: bool,
    schema: Option<&'static str>,
    table: Option<&str>,
    plugin_schema: Option<&str>,
    run: impl FnOnce(&Migrator) -> Vec<String>,
) -> Vec<String> {
    let log = Log::default();
    let mut db = Kiseri::new(SnapshotDialect {
        flavor,
        log: Arc::clone(&log),
        applied,
        schema,
    });
    if let Some(plugin_schema) = plugin_schema {
        db = db.with_schema(plugin_schema);
    }
    let mut migrator = Migrator::new(&db, [migration()]);
    if let Some(table) = table {
        migrator = migrator.table(table);
    }
    let mut seen = run(&migrator);
    seen.splice(0..0, std::mem::take(&mut *log.lock().unwrap()));
    seen
}

fn up(migrator: &Migrator) -> Vec<String> {
    block_on(migrator.migrate_to_latest()).unwrap();
    Vec::new()
}

fn down(migrator: &Migrator) -> Vec<String> {
    block_on(migrator.rollback_batch()).unwrap();
    Vec::new()
}

fn status(migrator: &Migrator) -> Vec<String> {
    block_on(migrator.status()).unwrap();
    Vec::new()
}

/// Every scenario, run on both dialects, as `## <dialect> <scenario>` and the statements under it.
fn snapshot() -> String {
    let mut out = String::new();
    for (name, flavor) in [("sqlite", Flavor::Sqlite), ("postgres", Flavor::Postgres)] {
        let session_schema = matches!(flavor, Flavor::Postgres).then_some("public");
        #[allow(clippy::type_complexity)]
        let scenarios: [(
            &str,
            bool,
            Option<&str>,
            Option<&'static str>,
            Option<&str>,
            fn(&Migrator) -> Vec<String>,
        ); 7] = [
            ("up", false, None, session_schema, None, up),
            ("up with a plugin", false, None, session_schema, Some("hogwarts"), up),
            ("down", true, None, session_schema, None, down),
            (
                "down on a named table",
                true,
                Some("hogwarts.sorting_hat"),
                session_schema,
                None,
                down,
            ),
            ("status", true, None, session_schema, None, status),
            ("status without the table", false, None, session_schema, None, status),
            (
                "status on a named table",
                true,
                Some("hogwarts.kiseri_migration"),
                Some("hogwarts"),
                None,
                status,
            ),
        ];
        for (label, applied, table, schema, plugin_schema, run) in scenarios {
            out.push_str(&format!("## {name} {label}\n"));
            for line in statements(flavor, applied, schema, table, plugin_schema, run) {
                out.push_str(&normalize(&line));
                out.push('\n');
            }
        }
    }
    out
}

#[test]
fn a_dialect_that_quotes_and_casts_its_own_way_gets_both_in_every_statement() {
    let seen = |applied: bool, run: fn(&Migrator) -> Vec<String>| {
        statements(Flavor::Backticks, applied, None, Some("hogwarts.sorting_hat"), None, run)
    };
    let sum = migration().checksum().to_owned();
    assert_eq!(
        seen(false, up).into_iter().map(|line| normalize(&line)).collect::<Vec<_>>(),
        [
            "create table if not exists `hogwarts`.`sorting_hat` (`name` varchar(255) primary key, `version` bigint not null, `batch` integer not null, `checksum` varchar(64) not null, `executed_at` timestamp not null, `execution_time_ms` integer not null) -- []".to_owned(),
            "select `name`, `version`, `batch`, `checksum`, cast(`executed_at` as char) as `executed_at` from `hogwarts`.`sorting_hat` order by `batch`, `version` -- []".to_owned(),
            "begin".to_owned(),
            "create table wizard (id integer); -- []".to_owned(),
            format!("insert into `hogwarts`.`sorting_hat` (`name`, `version`, `batch`, `checksum`, `executed_at`, `execution_time_ms`) values (?, ?, ?, ?, current_timestamp, ?) -- [Text(\"00000001_create_wizard_table\"), I64(1), I64(1), Text(\"{sum}\"), I64(0)]"),
            "commit".to_owned(),
        ]
    );
    assert_eq!(seen(true, down).last().map(String::as_str), Some("commit"));
    assert!(seen(true, down).contains(
        &"delete from `hogwarts`.`sorting_hat` where `name` = ? -- [Text(\"00000001_create_wizard_table\")]".to_owned()
    ));
}

#[test]
fn a_database_with_no_create_if_not_exists_looks_for_the_table_first() {
    let sum = migration().checksum().to_owned();
    let run = |applied: bool| {
        statements(Flavor::Mssql, applied, Some("dbo"), None, None, up)
            .into_iter()
            .map(|line| normalize(&line))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        run(false),
        [
            "select current_schema() as schema -- []".to_owned(),
            "create table [kiseri_migration] ([name] varchar(255) primary key, [version] bigint not null, [batch] integer not null, [checksum] varchar(64) not null, [executed_at] datetime2 not null, [execution_time_ms] integer not null) -- []".to_owned(),
            "select [name], [version], [batch], [checksum], cast([executed_at] as nvarchar(max)) as [executed_at] from [kiseri_migration] order by [batch], [version] -- []".to_owned(),
            "begin".to_owned(),
            "create table wizard (id integer); -- []".to_owned(),
            format!("insert into [kiseri_migration] ([name], [version], [batch], [checksum], [executed_at], [execution_time_ms]) values (@P1, @P2, @P3, @P4, current_timestamp, @P5) -- [Text(\"00000001_create_wizard_table\"), I64(1), I64(1), Text(\"{sum}\"), I64(0)]"),
            "commit".to_owned(),
        ]
    );
    // With the table there, the migrator creates nothing.
    assert!(
        run(true)
            .iter()
            .all(|line| !line.starts_with("create table [kiseri_migration]"))
    );
}

#[test]
fn the_migrators_statements_are_unchanged() {
    assert_eq!(snapshot(), SNAPSHOT);
}

/// The elapsed milliseconds of a run are timing, so they read as zero.
fn normalize(statement: &str) -> String {
    match statement.rsplit_once(", I64(") {
        Some((head, tail)) if statement.starts_with("insert into") && tail.ends_with(")]") => {
            format!("{head}, I64(0)]")
        }
        _ => statement.to_owned(),
    }
}

const SNAPSHOT: &str = r##"## sqlite up
create table if not exists "kiseri_migration" ("name" varchar(255) primary key, "version" bigint not null, "batch" integer not null, "checksum" varchar(64) not null, "executed_at" timestamp not null, "execution_time_ms" integer not null) -- []
select "name", "version", "batch", "checksum", cast("executed_at" as text) as "executed_at" from "kiseri_migration" order by "batch", "version" -- []
begin
create table wizard (id integer); -- []
insert into "kiseri_migration" ("name", "version", "batch", "checksum", "executed_at", "execution_time_ms") values (?, ?, ?, ?, current_timestamp, ?) -- [Text("00000001_create_wizard_table"), I64(1), I64(1), Text("76f0c63b3912b480b11e1c72bf1cb1809aa6b83e303622ba522e3fce719cfce4"), I64(0)]
commit
## sqlite up with a plugin
create table if not exists "kiseri_migration" ("name" varchar(255) primary key, "version" bigint not null, "batch" integer not null, "checksum" varchar(64) not null, "executed_at" timestamp not null, "execution_time_ms" integer not null) -- []
select "name", "version", "batch", "checksum", cast("executed_at" as text) as "executed_at" from "kiseri_migration" order by "batch", "version" -- []
begin
create table wizard (id integer); -- []
insert into "kiseri_migration" ("name", "version", "batch", "checksum", "executed_at", "execution_time_ms") values (?, ?, ?, ?, current_timestamp, ?) -- [Text("00000001_create_wizard_table"), I64(1), I64(1), Text("76f0c63b3912b480b11e1c72bf1cb1809aa6b83e303622ba522e3fce719cfce4"), I64(0)]
commit
## sqlite down
create table if not exists "kiseri_migration" ("name" varchar(255) primary key, "version" bigint not null, "batch" integer not null, "checksum" varchar(64) not null, "executed_at" timestamp not null, "execution_time_ms" integer not null) -- []
select "name", "version", "batch", "checksum", cast("executed_at" as text) as "executed_at" from "kiseri_migration" order by "batch", "version" -- []
begin
drop table wizard; -- []
delete from "kiseri_migration" where "name" = ? -- [Text("00000001_create_wizard_table")]
commit
## sqlite down on a named table
create table if not exists "hogwarts"."sorting_hat" ("name" varchar(255) primary key, "version" bigint not null, "batch" integer not null, "checksum" varchar(64) not null, "executed_at" timestamp not null, "execution_time_ms" integer not null) -- []
select "name", "version", "batch", "checksum", cast("executed_at" as text) as "executed_at" from "hogwarts"."sorting_hat" order by "batch", "version" -- []
begin
drop table wizard; -- []
delete from "hogwarts"."sorting_hat" where "name" = ? -- [Text("00000001_create_wizard_table")]
commit
## sqlite status
select "name", "version", "batch", "checksum", cast("executed_at" as text) as "executed_at" from "kiseri_migration" order by "batch", "version" -- []
## sqlite status without the table
## sqlite status on a named table
select "name", "version", "batch", "checksum", cast("executed_at" as text) as "executed_at" from "hogwarts"."kiseri_migration" order by "batch", "version" -- []
## postgres up
create table if not exists "kiseri_migration" ("name" varchar(255) primary key, "version" bigint not null, "batch" integer not null, "checksum" varchar(64) not null, "executed_at" timestamp not null, "execution_time_ms" integer not null) -- []
select "name", "version", "batch", "checksum", cast("executed_at" as text) as "executed_at" from "kiseri_migration" order by "batch", "version" -- []
begin
create table wizard (id integer); -- []
insert into "kiseri_migration" ("name", "version", "batch", "checksum", "executed_at", "execution_time_ms") values ($1, $2, $3, $4, current_timestamp, $5) -- [Text("00000001_create_wizard_table"), I64(1), I64(1), Text("76f0c63b3912b480b11e1c72bf1cb1809aa6b83e303622ba522e3fce719cfce4"), I64(0)]
commit
## postgres up with a plugin
create table if not exists "kiseri_migration" ("name" varchar(255) primary key, "version" bigint not null, "batch" integer not null, "checksum" varchar(64) not null, "executed_at" timestamp not null, "execution_time_ms" integer not null) -- []
select "name", "version", "batch", "checksum", cast("executed_at" as text) as "executed_at" from "kiseri_migration" order by "batch", "version" -- []
begin
create table wizard (id integer); -- []
insert into "kiseri_migration" ("name", "version", "batch", "checksum", "executed_at", "execution_time_ms") values ($1, $2, $3, $4, current_timestamp, $5) -- [Text("00000001_create_wizard_table"), I64(1), I64(1), Text("76f0c63b3912b480b11e1c72bf1cb1809aa6b83e303622ba522e3fce719cfce4"), I64(0)]
commit
## postgres down
create table if not exists "kiseri_migration" ("name" varchar(255) primary key, "version" bigint not null, "batch" integer not null, "checksum" varchar(64) not null, "executed_at" timestamp not null, "execution_time_ms" integer not null) -- []
select "name", "version", "batch", "checksum", cast("executed_at" as text) as "executed_at" from "kiseri_migration" order by "batch", "version" -- []
begin
drop table wizard; -- []
delete from "kiseri_migration" where "name" = $1 -- [Text("00000001_create_wizard_table")]
commit
## postgres down on a named table
create table if not exists "hogwarts"."sorting_hat" ("name" varchar(255) primary key, "version" bigint not null, "batch" integer not null, "checksum" varchar(64) not null, "executed_at" timestamp not null, "execution_time_ms" integer not null) -- []
select "name", "version", "batch", "checksum", cast("executed_at" as text) as "executed_at" from "hogwarts"."sorting_hat" order by "batch", "version" -- []
begin
drop table wizard; -- []
delete from "hogwarts"."sorting_hat" where "name" = $1 -- [Text("00000001_create_wizard_table")]
commit
## postgres status
select current_schema() as schema -- []
select "name", "version", "batch", "checksum", cast("executed_at" as text) as "executed_at" from "kiseri_migration" order by "batch", "version" -- []
## postgres status without the table
select current_schema() as schema -- []
## postgres status on a named table
select "name", "version", "batch", "checksum", cast("executed_at" as text) as "executed_at" from "hogwarts"."kiseri_migration" order by "batch", "version" -- []
"##;
