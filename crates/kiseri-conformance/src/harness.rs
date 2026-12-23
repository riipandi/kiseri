//! What a driver supplies to run the suite.

use std::any::Any;
use std::future::{Future, poll_fn};

use kiseri::driver::{Driver, QueryResult};
use kiseri::operation_node::{RawNode, RootNode};
use kiseri::{CompiledQuery, Kiseri, QueryId, Result};

/// The intended differences between drivers. A case asserts the behavior its field names, so a driver
/// that differs says how here instead of skipping a case.
#[derive(Debug, Clone, Copy)]
pub struct Profile {
    /// An `insert` reports the new row's id in `InsertResult::insert_id`. SQLite does (the last
    /// inserted rowid); Postgres reports none, as Kysely's `PostgresDriver` does.
    pub reports_insert_id: bool,
    /// JSON, UUID, and date values are stored in their own column types and come back as their own
    /// `Value` variants (Postgres). Without it they are encoded (SQLite: JSON and dates as text, a UUID
    /// as a 16-byte blob) and come back as text or bytes, which `FromValue` parses.
    pub native_value_types: bool,
    /// `DatabaseError::code` of a unique constraint violation (SQLite's extended result code,
    /// Postgres's SQLSTATE). `None` for a driver whose database sends no codes: the case then asserts
    /// that `code()` is `None` and still checks `kind()`.
    pub unique_violation_code: Option<&'static str>,
    /// `DatabaseError::code` of a primary key violation, or `None` as above.
    pub primary_key_violation_code: Option<&'static str>,
    /// `DatabaseError::code` of a statement naming a table that does not exist, or `None` as above.
    pub missing_table_code: Option<&'static str>,
    /// The outer `Kiseri` finds no connection while a transaction or a `connection` block holds the
    /// only one, and fails with `ConnectionBusy` after the driver's acquire timeout (SQLite; Kysely
    /// hangs there). With a pool it takes another connection (Postgres).
    pub single_connection: bool,
    /// `set_isolation_level` and `set_access_mode` reach the database (Postgres: a read-only
    /// transaction refuses writes, and the begin statement fails for a level it lacks). Without it
    /// the driver ignores both, as Kysely's SQLite dialect does.
    pub transaction_settings: bool,
    /// `Transaction::savepoint`, `rollback_to_savepoint`, and `release_savepoint` run. Without it
    /// they fail with `Error::UnsupportedClause` before any SQL reaches the database (DuckDB, where
    /// the statement is a parse error that would abort the transaction).
    pub savepoints: bool,
    /// A transaction takes an isolation level: the database runs it or the driver ignores it
    /// (`transaction_settings` says which). Without it starting a transaction that sets a level
    /// fails with `Error::UnsupportedClause` before any SQL reaches the database (DuckDB); an
    /// access mode is not refused.
    pub isolation_levels: bool,
    /// `on_delete` and `on_update` take `cascade`, `set null`, and `set default`. Without it the
    /// compiler refuses them and the foreign key keeps its default, restrict (DuckDB).
    pub foreign_key_actions: bool,
    /// A failed statement leaves the transaction unusable until a rollback or a savepoint rollback,
    /// and a commit returns `TransactionAborted` (Postgres, where a bare `COMMIT` would pass for a
    /// rollback). Without it the transaction goes on after an ordinary failure (SQLite).
    pub aborts_after_error: bool,
    /// The driver can create a `temp` table, which lives and dies with the connection that made it
    /// (SQLite, Postgres). Without it the database refuses one (libSQL over HTTP has no
    /// connection-bound state), and the case that pins a connection with a table uses a regular
    /// table, which every connection sees.
    pub temp_tables: bool,
    /// Under `CancelStrategy::IgnoreQuery` a dropped statement keeps running to its end and commits
    /// (SQLite, Postgres). Without it the database cancels the statement when its caller goes away
    /// (libSQL's server), and the case asserts that the change never lands.
    pub ignore_query_finishes: bool,
    /// Two migrators on one database serialize, so each migration runs once and both finish: SQLite
    /// through its single connection, Postgres through the advisory lock. Without it the migrators
    /// race, and the case asserts only that one of them finishes and no migration is recorded twice.
    pub migration_lock: bool,
    /// A scalar subquery in this dialect that never returns, to compare an id against
    /// (`id < <expression>`). The long-query cases drop it and expect the connection back.
    /// Dialect text, not a behavior difference.
    pub endless_number: &'static str,
    /// Like `endless_number`, but it returns after a moment (more than 1,000,000), so a statement
    /// holding it runs on after its future is dropped and then finishes.
    pub slow_number: &'static str,
    /// `returning` runs on an `insert`. MySQL refuses it; without it the case asserts that the
    /// compiler refuses (`Error::UnsupportedClause`) and reads the row back with a select.
    pub returning_insert: bool,
    /// `returning` runs on an `update`, as `returning_insert` says for an `insert`.
    pub returning_update: bool,
    /// `returning` runs on a `delete`, as `returning_insert` says for an `insert`.
    pub returning_delete: bool,
    /// `on conflict` runs. MySQL has `ignore` and `on duplicate key update` instead, and the case
    /// runs those and asserts that the compiler refuses `on conflict`.
    pub on_conflict: bool,
    /// An `update` takes a `from` table and joins. Without it the compiler refuses.
    pub update_from: bool,
    /// A `with` clause goes before an `insert`. Without it the compiler refuses.
    pub with_before_insert: bool,
    /// `with .. as materialized` and `as not materialized` run. Without it the compiler refuses.
    pub materialized_ctes: bool,
    /// An aggregate takes `filter (where ..)`. Without it the compiler refuses.
    pub aggregate_filter: bool,
    /// `create index if not exists` and `drop index if exists` run. Without it the compiler refuses
    /// both.
    pub index_if_exists: bool,
    /// `drop index` names its table (`drop index name on table`), as MySQL requires; the other
    /// databases name the index only.
    pub drop_index_on_table: bool,
    /// A `create index` takes a `where` (a partial index). Without it the compiler refuses.
    pub partial_indexes: bool,
    /// An inline `references` on a column is enforced. MySQL parses and ignores it, so the case
    /// declares the foreign key as a table constraint there.
    pub inline_references: bool,
    /// DDL runs inside a transaction and rolls back with it (SQLite, Postgres). Without it a
    /// statement commits as it runs (MySQL), so a migration that fails half-way leaves its earlier
    /// statements behind and a `rollback` does not undo a `create table`.
    pub transactional_ddl: bool,
    /// `InsertResult::insert_id` of a multi-row `insert` is the id of its first row (MySQL's OK
    /// packet). Without it, it is the id of the last row (SQLite).
    pub first_insert_id: bool,
    /// The column type a case uses for text that carries a default, a unique constraint, or a key:
    /// `text` where the database allows it, a `varchar` where it does not (MySQL can neither
    /// index nor give a literal default to a `text` column). Dialect text, not a behavior
    /// difference.
    pub text_type: &'static str,
    /// The type name `cast(.. as ..)` takes for a 64-bit integer: `bigint`, or `signed` where the
    /// database has no `bigint` cast target (MySQL). Dialect text. A `sum` is a decimal on MySQL,
    /// and the cases cast it to read it as a number.
    pub cast_integer: &'static str,
    /// The type name `cast(.. as ..)` takes for a double: `double precision`, or `double`.
    /// Dialect text.
    pub cast_float: &'static str,
    /// A UUID column has no type of its own and holds the hyphenated text (MySQL's `char(36)`), so
    /// the value comes back as text and `FromValue` parses it. Without it the column is a UUID type
    /// (`native_value_types`) or a 16-byte blob.
    pub uuid_as_text: bool,
    /// The columns of a view report the nullability and default of the table columns they read
    /// (MySQL). Without it they are nullable and have no default.
    pub view_columns_keep_shape: bool,
    /// `DatabaseError::table` names the table of a not-null violation. MySQL's error carries the
    /// column only.
    pub not_null_names_table: bool,
    /// `DatabaseError::table` names the table of a unique violation. MariaDB's message names the
    /// index only (`for key 'name'`), so there is no table to read.
    pub unique_names_table: bool,
    /// An index takes an expression (`create index .. ((lower(name)))`). MariaDB has no functional
    /// index, and the case asserts that the server rejects it.
    pub functional_indexes: bool,
    /// A JSON value comes back as text even where the other value types come back native: MariaDB's
    /// `json` is an alias of `longtext`, so the column type says nothing about JSON.
    pub json_as_text: bool,
    /// `update a, b set ..` and `delete from a, b using ..` run (MySQL, MariaDB). Without it the
    /// compiler refuses both.
    pub multi_table_writes: bool,
    /// A `format` that `explain` takes: `Json` where the database has one, `None` where it has no
    /// `format` (SQLite), and the case asserts the compiler's refusal.
    pub explain_format: Option<kiseri::ExplainFormat>,
    /// An option `explain` takes and the database runs on a `select` (`analyze` on Postgres and
    /// MySQL, `extended` on MariaDB, `query plan` on SQLite). It is raw SQL, so it is dialect text.
    pub explain_options: &'static str,
    /// A second statement after a `;` in raw SQL is rejected. SQL Server runs it: T-SQL needs no
    /// separator between statements, so a scan of the text cannot be exact, and the case asserts
    /// that the second statement ran. Raw text is trusted everywhere.
    pub rejects_second_statement: bool,
    /// `create table .. as select` runs. SQL Server has `select .. into` instead, and the server
    /// rejects the statement.
    pub create_table_as: bool,
    /// `alter table .. rename column` and `rename to` run. SQL Server renames through `sp_rename`,
    /// and the server rejects the statements.
    pub alter_table_renames: bool,
    /// `drop index if exists` runs, apart from `create index if not exists` (`index_if_exists`),
    /// which SQL Server refuses while it takes the drop.
    pub drop_index_if_exists: bool,
    /// `explain` returns a plan. SQL Server has none (the plan is a session option), and the server
    /// rejects the statement.
    pub explain: bool,
    /// `on duplicate key update` and `ignore` run, for a database without `on conflict` (MySQL).
    /// Without both, the compiler refuses all three upsert forms (SQL Server).
    pub duplicate_key_upserts: bool,
    /// A view column is `not null` where its table column is, though it keeps no default (SQL
    /// Server). Read only where `view_columns_keep_shape` is off.
    pub view_columns_keep_nullability: bool,
    /// Transactions run. Without them starting one fails with `Error::UnsupportedClause` before the
    /// closure or any SQL runs, and so does a seed, which is one transaction (ClickHouse).
    pub transactions: bool,
    /// Unique, primary, and foreign keys are enforced. Without it a primary key takes duplicates and
    /// the compiler refuses the other two (ClickHouse, where a primary key only sorts the table).
    pub enforced_keys: bool,
    /// An `update` and a `delete` report how many rows they changed. ClickHouse says nothing, so the
    /// results show 0, and the cases read the rows back.
    pub change_counts: bool,
    /// A column takes null unless it is `not null`. A ClickHouse column does so only when its type is
    /// `Nullable(..)`.
    pub nullable_by_default: bool,
    /// The database numbers the seed's keys itself. ClickHouse has no auto-increment, so the key has
    /// a default expression there, whose values only grow.
    pub auto_increment: bool,
    /// `insert into .. default values` runs. Without it the server rejects the statement (ClickHouse).
    pub default_values: bool,
    /// `explain` takes an `insert`, an `update`, and a `delete`. Without it the server rejects them
    /// (ClickHouse explains a `select` only). Read only where `explain` is on.
    pub explain_writes: bool,
    /// `with .. as not materialized` runs. Without it the server rejects the statement, though it
    /// takes `as materialized` (ClickHouse). Read only where `materialized_ctes` is on.
    pub not_materialized_ctes: bool,
    /// The builder's `create index` runs. ClickHouse needs a `type` the builder does not write, so
    /// the server rejects the statement.
    pub create_index: bool,
    /// A date and time without a zone is stored as an instant and comes back as `Value::Timestamp`,
    /// in UTC (ClickHouse). Without it the column keeps the civil date and time.
    pub datetime_is_instant: bool,
    /// SQL may follow the `values` of an `insert`, a comment included. Without it the server reads
    /// it as one more row and fails (ClickHouse 26.3; 26.8 takes a comment).
    pub sql_after_values: bool,
}

impl Profile {
    /// What an `update` or a `delete` that changed `rows` rows reports.
    pub(crate) fn changed(&self, rows: u64) -> u64 {
        if self.change_counts { rows } else { 0 }
    }
}

/// A database made for one case: a `Kiseri` over the seed, and the driver's [`Profile`].
pub struct Fixture {
    /// Runs the case's queries.
    pub db: Kiseri,
    /// The driver `db` runs on, for cases that read chunks or hold a connection themselves.
    pub driver: Box<dyn Driver>,
    /// What this driver does differently.
    pub profile: Profile,
    /// The schema the case's tables live in, as `TableMetadata::schema` reports it: `None` where the
    /// database has no schemas (SQLite), the per-case schema on Postgres.
    pub schema: Option<String>,
    // Dropped after `db`, so a guard can remove the database once the connections are gone.
    _guard: Box<dyn Any>,
}

impl Fixture {
    /// A fixture whose `guard` is kept until the case ends (a schema to drop, a file to remove).
    /// `driver` is the one `db` was built on (a clone, where the driver is cheap to clone).
    pub fn new(db: Kiseri, driver: impl Driver + 'static, profile: Profile, guard: impl Any) -> Self {
        Self {
            db,
            driver: Box::new(driver),
            profile,
            schema: None,
            _guard: Box::new(guard),
        }
    }

    /// Names the schema the case's tables live in.
    pub fn in_schema(mut self, schema: impl Into<String>) -> Self {
        self.schema = Some(schema.into());
        self
    }

    /// Runs statements as written, one query each, on one connection: setup the builders cannot
    /// express (a view).
    pub async fn run(&self, statements: &[&'static str]) -> Result<()> {
        let mut connection = self.driver.acquire_connection().await?;
        for sql in statements {
            let query = CompiledQuery {
                sql: (*sql).to_owned(),
                parameters: Vec::new(),
                query: RootNode::Raw(RawNode::new(*sql, Vec::new())),
                query_id: QueryId::new(),
            };
            connection.execute_query(&query).await?;
        }
        self.driver.release_connection(connection).await
    }

    /// What `query` yields through the driver, chunk by chunk, until the stream ends. The connection
    /// goes back before this returns.
    pub async fn chunks(&self, query: &CompiledQuery, chunk_size: usize) -> Vec<Result<QueryResult>> {
        let mut connection = self.driver.acquire_connection().await.unwrap();
        let mut stream = connection.stream_query(query, chunk_size);
        let mut chunks = Vec::new();
        while let Some(chunk) = poll_fn(|cx| stream.as_mut().poll_next(cx)).await {
            chunks.push(chunk);
        }
        drop(stream);
        self.driver.release_connection(connection).await.unwrap();
        chunks
    }
}

/// A driver under test: a fresh seeded database per case, and a way to run a future.
pub trait Harness {
    /// This driver's intended differences.
    fn profile() -> Profile;

    /// Runs a future to completion on the driver's runtime.
    fn block_on<T>(future: impl Future<Output = T>) -> T;

    /// A fresh database holding the [`seed`](crate::seed) for this driver's dialect. The driver
    /// holds one connection or a pool of two, and a case may rely on no more than that.
    fn seeded() -> impl Future<Output = Fixture>;
}
