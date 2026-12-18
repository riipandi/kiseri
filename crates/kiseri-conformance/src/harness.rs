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
