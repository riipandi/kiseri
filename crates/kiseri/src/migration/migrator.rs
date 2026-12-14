//! Mirrors Kysely's `migration/migrator.ts`: runs migrations against a database.
//!
//! One run pins one connection, takes the adapter's lock on it, creates the migration table if it
//! is missing, validates before it touches anything, then runs each migration and records it in
//! the same transaction when the database rolls DDL back.

use std::sync::Arc;
use std::time::{Duration, Instant};

use super::migration::{Kind, sort_and_check};
use super::{
    DEFAULT_MIGRATION_TABLE, Migration, MigrationDirection, MigrationError, MigrationInfo, MigrationResult,
    MigrationState, MigrationStatus,
};
use crate::executor::{Pinned, PinnedGuard};
use crate::operation_node::{ExpressionNode, RawNode, RootNode};
use crate::parser::table_parser::parse_table;
use crate::query_builder::QueryContext;
use crate::query_creator::QueryCreator;
use crate::query_id::QueryId;
use crate::sql::{self, AssertSqlSafe};
use crate::{CancelStrategy, Error, Kiseri, Result, Value};

type InfoHook = Arc<dyn Fn(&MigrationInfo) + Send + Sync>;
type ResultHook = Arc<dyn Fn(&MigrationResult) + Send + Sync>;
type FailedHook = Arc<dyn Fn(&MigrationInfo, &Error) + Send + Sync>;

/// Runs [`Migration`]s against a database and records them in a table.
///
/// Every operation holds one connection for its whole run, takes the database's migration lock
/// (an advisory lock on Postgres, so two migrators never overlap), creates the table if it is
/// missing, and validates before it runs anything: an applied migration whose file is gone, one
/// whose file changed (unless [`ignore_checksum`](Self::ignore_checksum)), a pending migration
/// below the latest applied one (unless [`allow_unordered`](Self::allow_unordered)), and, going
/// down, a migration with no `down`. A migration with a problem fails the run before anything
/// runs.
///
/// Each migration runs in its own transaction and its row is written in the same one, so a
/// failure leaves neither its changes nor its row, and the migrations before it keep theirs. A
/// migration that opts out (`-- +kiseri NO TRANSACTION`, `Migration::transaction(false)`) runs
/// on its own, and a database that cannot roll DDL back runs every migration that way.
///
/// A batch is every migration one run applied: [`rollback_batch`](Self::rollback_batch) undoes
/// the last one. Operations return what ran; the first failure stops the run and comes back as
/// [`MigrationError::Failed`], which holds the results before it.
///
/// ```no_run
/// use kiseri::Kiseri;
/// use kiseri::migration::{Migration, Migrator};
///
/// # async fn run(db: Kiseri) -> kiseri::Result<()> {
/// let migrations = [Migration::sql(
///     "000001_create_wizard_table.sql",
///     "-- +kiseri Up\n\
///      create table wizard (id integer primary key, first_name text not null);\n\
///      -- +kiseri Down\n\
///      drop table wizard;\n",
/// )];
/// let migrator = Migrator::new(&db, migrations).on_migrated(|result| println!("{} ran", result.name));
/// let applied = migrator.migrate_to_latest().await?;
/// assert_eq!(applied.len(), 1);
/// # Ok(())
/// # }
/// ```
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct Migrator {
    db: Kiseri,
    migrations: Vec<Migration>,
    table: String,
    allow_unordered: bool,
    ignore_checksum: bool,
    on_migrating: Option<InfoHook>,
    on_migrated: Option<ResultHook>,
    on_failed: Option<FailedHook>,
}

enum Operation {
    ToLatest,
    Up,
    Down(usize),
    To(String),
    RollbackBatch,
    Reset,
}

struct Applied {
    name: String,
    version: u64,
    batch: u32,
    checksum: String,
    executed_at: String,
}

struct Step<'m> {
    migration: &'m Migration,
    direction: MigrationDirection,
    batch: u32,
}

/// Kills the session of the migration connection when a run is dropped between taking the lock
/// and releasing it: a session-level advisory lock would otherwise go back to the pool with the
/// connection and block every later run.
struct HeldLock(Option<Arc<Pinned>>);

impl Drop for HeldLock {
    fn drop(&mut self) {
        if let Some(pinned) = self.0.take() {
            pinned.kill_session();
        }
    }
}

impl Migrator {
    /// A migrator for `migrations` on `db`. The migrations are sorted by version when an
    /// operation runs, and two with one version fail it.
    ///
    /// Since v0.1.0.
    pub fn new(db: &Kiseri, migrations: impl IntoIterator<Item = Migration>) -> Self {
        Self {
            db: db.clone(),
            migrations: migrations.into_iter().collect(),
            table: DEFAULT_MIGRATION_TABLE.to_owned(),
            allow_unordered: false,
            ignore_checksum: false,
            on_migrating: None,
            on_migrated: None,
            on_failed: None,
        }
    }

    /// Sets the table that records applied migrations (default `kiseri_migration`), as
    /// `table` or `schema.table`.
    ///
    /// Since v0.1.0.
    #[must_use]
    pub fn table(mut self, name: impl Into<String>) -> Self {
        self.table = name.into();
        self
    }

    /// Lets a pending migration with a lower version than an applied one run, in version order
    /// in a new batch. Off by default: it fails the run, naming the migration.
    ///
    /// Since v0.1.0.
    #[must_use]
    pub fn allow_unordered(mut self, enabled: bool) -> Self {
        self.allow_unordered = enabled;
        self
    }

    /// Runs even when an applied migration's file has changed since it ran. Off by default; for
    /// an emergency fix of a migration that already ran.
    ///
    /// Since v0.1.0.
    #[must_use]
    pub fn ignore_checksum(mut self, enabled: bool) -> Self {
        self.ignore_checksum = enabled;
        self
    }

    /// Calls `hook` before each migration runs. Hooks are synchronous and run on the task that
    /// runs the migrations; spawn a task of your own for async work.
    ///
    /// Since v0.1.0.
    #[must_use]
    pub fn on_migrating(mut self, hook: impl Fn(&MigrationInfo) + Send + Sync + 'static) -> Self {
        self.on_migrating = Some(Arc::new(hook));
        self
    }

    /// Calls `hook` after each migration ran and was recorded.
    ///
    /// Since v0.1.0.
    #[must_use]
    pub fn on_migrated(mut self, hook: impl Fn(&MigrationResult) + Send + Sync + 'static) -> Self {
        self.on_migrated = Some(Arc::new(hook));
        self
    }

    /// Calls `hook` when a migration fails, with the error the database or the migration gave.
    /// The run stops after it.
    ///
    /// Since v0.1.0.
    #[must_use]
    pub fn on_failed(mut self, hook: impl Fn(&MigrationInfo, &Error) + Send + Sync + 'static) -> Self {
        self.on_failed = Some(Arc::new(hook));
        self
    }

    /// Applies every pending migration in version order, as one batch.
    ///
    /// Since v0.1.0.
    pub async fn migrate_to_latest(&self) -> Result<Vec<MigrationResult>> {
        self.run(Operation::ToLatest).await
    }

    /// Applies the next pending migration, as a batch of its own.
    ///
    /// Since v0.1.0.
    pub async fn migrate_up(&self) -> Result<Vec<MigrationResult>> {
        self.run(Operation::Up).await
    }

    /// Rolls back the last `steps` applied migrations, newest first, whatever batch they are in.
    ///
    /// Since v0.1.0.
    pub async fn migrate_down(&self, steps: usize) -> Result<Vec<MigrationResult>> {
        self.run(Operation::Down(steps)).await
    }

    /// Goes up or down to `name`, which stays applied: up applies the pending migrations through
    /// it, down rolls back the ones applied after it. A name that is neither applied nor pending
    /// is [`MigrationError::NotFound`].
    ///
    /// Since v0.1.0.
    pub async fn migrate_to(&self, name: &str) -> Result<Vec<MigrationResult>> {
        self.run(Operation::To(name.to_owned())).await
    }

    /// Rolls back every migration of the last batch, newest first.
    ///
    /// Since v0.1.0.
    pub async fn rollback_batch(&self) -> Result<Vec<MigrationResult>> {
        self.run(Operation::RollbackBatch).await
    }

    /// Rolls back every applied migration, newest first.
    ///
    /// Since v0.1.0.
    pub async fn reset(&self) -> Result<Vec<MigrationResult>> {
        self.run(Operation::Reset).await
    }

    /// Lists every migration, in version order, with where it stands: applied, pending, changed
    /// since it ran, or applied with no file. It reads only; a database with no migration table
    /// shows every migration as pending.
    ///
    /// Since v0.1.0.
    pub async fn status(&self) -> Result<Vec<MigrationStatus>> {
        let migrations = sort_and_check(self.migrations.clone())?;
        let (creator, pinned) = self.pin().await?;
        let applied = self.read_status_rows(&creator).await;
        pinned.close().await;
        Ok(status_of(&migrations, &applied?))
    }

    async fn pin(&self) -> Result<(QueryCreator, Arc<Pinned>)> {
        // A dropped query kills the session: the connection holds the migration lock.
        let context = QueryContext {
            cancel_strategy: CancelStrategy::KillSession,
            ..self.db.context.clone()
        };
        let pinned = Pinned::open(&context.driver, None).await?;
        Ok((QueryCreator::new(context.pinned_to(&pinned)), pinned))
    }

    async fn run(&self, operation: Operation) -> Result<Vec<MigrationResult>> {
        let migrations = sort_and_check(self.migrations.clone())?;
        let (creator, pinned) = self.pin().await?;
        let _guard = PinnedGuard(Arc::clone(&pinned));
        let adapter = Arc::clone(&self.db.context.adapter);

        let mut held = HeldLock(Some(Arc::clone(&pinned)));
        if let Err(error) = adapter.acquire_migration_lock(&creator).await {
            // The lock may be taken even though reading its answer failed.
            held.0 = None;
            pinned.kill_session();
            return Err(error);
        }
        let outcome = self.run_locked(&creator, &pinned, &migrations, operation).await;
        let released = adapter.release_migration_lock(&creator).await;
        held.0 = None;
        if released.is_err() {
            // The server frees a session lock when the session ends; do not hand the connection
            // back with one on it. The run's own outcome is what the caller needs.
            pinned.kill_session();
        } else {
            pinned.close().await;
        }
        outcome
    }

    async fn run_locked(
        &self,
        creator: &QueryCreator,
        pinned: &Arc<Pinned>,
        migrations: &[Migration],
        operation: Operation,
    ) -> Result<Vec<MigrationResult>> {
        self.ensure_table(creator).await?;
        let applied = self.read_applied(creator).await?;
        let steps = self.plan(migrations, &applied, &operation)?;
        self.execute(creator, pinned, steps).await
    }

    async fn ensure_table(&self, creator: &QueryCreator) -> Result<()> {
        creator
            .schema()
            .create_table(&self.table)
            .if_not_exists()
            .add_column_with("name", "varchar(255)", |column| column.primary_key())
            .add_column_with("version", "bigint", |column| column.not_null())
            .add_column_with("batch", "integer", |column| column.not_null())
            .add_column_with("checksum", "varchar(64)", |column| column.not_null())
            .add_column_with("executed_at", "timestamp", |column| column.not_null())
            .add_column_with("execution_time_ms", "integer", |column| column.not_null())
            .execute()
            .await
    }

    /// The applied migrations in the order they ran: by batch, then by version.
    async fn read_applied(&self, creator: &QueryCreator) -> Result<Vec<Applied>> {
        let table = sql::table(&self.table).into_node()?;
        let result = run_raw(
            creator,
            &[
                "select \"name\", \"version\", \"batch\", \"checksum\", cast(\"executed_at\" as text) as \"executed_at\" from ",
                " order by \"batch\", \"version\"",
            ],
            vec![table],
        )
        .await?;
        result
            .rows
            .iter()
            .map(|row| {
                Ok(Applied {
                    name: row.get("name")?,
                    version: row.get("version")?,
                    batch: row.get("batch")?,
                    checksum: row.get("checksum")?,
                    executed_at: row.get("executed_at")?,
                })
            })
            .collect()
    }

    /// Like `read_applied`, but a database without the table has nothing applied.
    ///
    /// A name with no schema is looked up where `ensure_table` would create it: the connection's
    /// current schema. Matching any schema would find another schema's table, which the unqualified
    /// read does not resolve to.
    async fn read_status_rows(&self, creator: &QueryCreator) -> Result<Vec<Applied>> {
        let wanted = parse_table(&self.table)?.table;
        let schema = match &wanted.schema {
            Some(schema) => Some(schema.name.clone()),
            None => current_schema(creator).await?,
        };
        let tables = creator
            .introspection()
            .get_tables_with(crate::introspection::DatabaseMetadataOptions {
                with_internal_tables: true,
            })
            .await?;
        let exists = tables.iter().any(|table| {
            table.name == wanted.identifier.name
                && schema
                    .as_ref()
                    .is_none_or(|schema| table.schema.as_ref() == Some(schema))
        });
        if exists {
            self.read_applied(creator).await
        } else {
            Ok(Vec::new())
        }
    }

    /// Checks the applied migrations against the list, then picks the steps `operation` asks for.
    /// Nothing has run yet, so an error here changes nothing.
    fn plan<'m>(
        &self,
        migrations: &'m [Migration],
        applied: &[Applied],
        operation: &Operation,
    ) -> std::result::Result<Vec<Step<'m>>, MigrationError> {
        for row in applied {
            let Some(migration) = migrations.iter().find(|migration| migration.name() == row.name) else {
                return Err(MigrationError::Missing {
                    migration: row.name.clone(),
                });
            };
            if !self.ignore_checksum && migration.checksum() != row.checksum {
                return Err(MigrationError::ChecksumMismatch {
                    migration: row.name.clone(),
                    applied: row.checksum.clone(),
                    current: migration.checksum().to_owned(),
                });
            }
        }
        let pending: Vec<&Migration> = migrations
            .iter()
            .filter(|migration| !applied.iter().any(|row| row.name == migration.name()))
            .collect();
        if !self.allow_unordered
            && let Some(latest) = applied.iter().max_by_key(|row| row.version)
            && let Some(first) = pending.iter().find(|migration| migration.version() < latest.version)
        {
            return Err(MigrationError::OutOfOrder {
                migration: first.name().to_owned(),
                latest: latest.name.clone(),
            });
        }

        let batch = applied.iter().map(|row| row.batch).max().unwrap_or(0);
        let up = |migrations: &[&'m Migration]| -> Vec<Step<'m>> {
            migrations
                .iter()
                .map(|migration| Step {
                    migration,
                    direction: MigrationDirection::Up,
                    batch: batch + 1,
                })
                .collect()
        };
        let down = |rows: &[Applied]| -> Vec<Step<'m>> {
            rows.iter()
                .rev()
                .filter_map(|row| {
                    migrations
                        .iter()
                        .find(|migration| migration.name() == row.name)
                        .map(|migration| Step {
                            migration,
                            direction: MigrationDirection::Down,
                            batch: row.batch,
                        })
                })
                .collect()
        };
        let steps = match operation {
            Operation::ToLatest => up(&pending),
            Operation::Up => up(&pending[..pending.len().min(1)]),
            Operation::Down(count) => down(&applied[applied.len().saturating_sub(*count)..]),
            Operation::RollbackBatch => {
                let first = applied
                    .iter()
                    .position(|row| row.batch == batch)
                    .unwrap_or(applied.len());
                down(&applied[first..])
            }
            Operation::Reset => down(applied),
            Operation::To(name) => {
                if let Some(index) = applied.iter().position(|row| row.name == *name) {
                    down(&applied[index + 1..])
                } else if let Some(index) = pending.iter().position(|migration| migration.name() == name) {
                    up(&pending[..=index])
                } else {
                    return Err(MigrationError::NotFound { name: name.clone() });
                }
            }
        };
        if let Some(step) = steps
            .iter()
            .find(|step| step.direction == MigrationDirection::Down && !step.migration.has_down())
        {
            return Err(MigrationError::Irreversible {
                migration: step.migration.name().to_owned(),
            });
        }
        Ok(steps)
    }

    async fn execute(
        &self,
        creator: &QueryCreator,
        pinned: &Arc<Pinned>,
        steps: Vec<Step<'_>>,
    ) -> Result<Vec<MigrationResult>> {
        let transactional = self.db.context.adapter.supports_transactional_ddl();
        let mut completed = Vec::with_capacity(steps.len());
        for step in steps {
            let info = MigrationInfo {
                name: step.migration.name().to_owned(),
                version: step.migration.version(),
                direction: step.direction,
                batch: step.batch,
            };
            if let Some(hook) = &self.on_migrating {
                hook(&info);
            }
            match self.run_step(creator, pinned, &step, transactional).await {
                Ok(duration) => {
                    let result = MigrationResult {
                        name: info.name,
                        direction: step.direction,
                        batch: step.batch,
                        duration,
                    };
                    if let Some(hook) = &self.on_migrated {
                        hook(&result);
                    }
                    completed.push(result);
                }
                Err(cause) => {
                    if let Some(hook) = &self.on_failed {
                        hook(&info, &cause);
                    }
                    return Err(MigrationError::Failed {
                        migration: info.name,
                        direction: step.direction,
                        cause: Box::new(cause),
                        completed,
                    }
                    .into());
                }
            }
        }
        Ok(completed)
    }

    /// Runs one migration and writes its row, in one transaction when the database and the
    /// migration allow it. Returns how long the migration itself took.
    async fn run_step(
        &self,
        creator: &QueryCreator,
        pinned: &Arc<Pinned>,
        step: &Step<'_>,
        transactional: bool,
    ) -> Result<Duration> {
        let strategy = CancelStrategy::KillSession;
        let in_transaction = transactional && step.migration.uses_transaction();
        if in_transaction {
            pinned.begin_in_place(strategy).await?;
        }
        let outcome = async {
            let started = Instant::now();
            run_body(creator, step).await?;
            let elapsed = started.elapsed();
            self.record(creator, step, elapsed).await?;
            Ok(elapsed)
        }
        .await;
        if !in_transaction {
            return outcome;
        }
        let outcome = match outcome {
            Ok(elapsed) => pinned.commit_in_place(strategy).await.map(|()| elapsed),
            Err(error) => Err(error),
        };
        if outcome.is_err() {
            // A rollback that fails too (the connection is gone) changes nothing for the caller.
            let _ = pinned.rollback_in_place(strategy).await;
        }
        outcome
    }

    async fn record(&self, creator: &QueryCreator, step: &Step<'_>, elapsed: Duration) -> Result<()> {
        let table = sql::table(&self.table).into_node()?;
        let migration = step.migration;
        match step.direction {
            MigrationDirection::Up => {
                // `integer` is 32 bits on Postgres; a migration that long saturates.
                let millis = i64::from(i32::try_from(elapsed.as_millis()).unwrap_or(i32::MAX));
                let value = |value: Value| sql::val(value).into_node();
                run_raw(
                    creator,
                    &[
                        "insert into ",
                        " (\"name\", \"version\", \"batch\", \"checksum\", \"executed_at\", \"execution_time_ms\") values (",
                        ", ",
                        ", ",
                        ", ",
                        ", current_timestamp, ",
                        ")",
                    ],
                    vec![
                        table,
                        value(migration.name().into())?,
                        // INVARIANT: a version is at most `i64::MAX`, checked when the file name parses.
                        value(Value::I64(migration.version() as i64))?,
                        value(Value::I64(i64::from(step.batch)))?,
                        value(migration.checksum().into())?,
                        value(Value::I64(millis))?,
                    ],
                )
                .await
                .map(drop)
            }
            MigrationDirection::Down => run_raw(
                creator,
                &["delete from ", " where \"name\" = "],
                vec![table, sql::val(migration.name()).into_node()?],
            )
            .await
            .map(drop),
        }
    }
}

/// Runs the up or down of a migration on the migrator's connection.
async fn run_body(creator: &QueryCreator, step: &Step<'_>) -> Result<()> {
    let irreversible = || {
        Error::from(MigrationError::Irreversible {
            migration: step.migration.name().to_owned(),
        })
    };
    match (&step.migration.kind, step.direction) {
        (Kind::Sql { up, .. }, MigrationDirection::Up) => run_sql(creator, up).await,
        (Kind::Sql { down, .. }, MigrationDirection::Down) => run_sql(creator, down).await,
        (Kind::Rust { up, .. }, MigrationDirection::Up) => up(creator).await,
        (Kind::Rust { down, .. }, MigrationDirection::Down) => match down {
            Some(down) => down(creator).await,
            None => Err(irreversible()),
        },
        (Kind::Invalid(error), _) => Err(error.clone().into()),
    }
}

/// Runs each statement of a SQL migration as a statement of its own, since Postgres prepares one
/// at a time.
async fn run_sql(creator: &QueryCreator, statements: &[String]) -> Result<()> {
    for statement in statements {
        // The text is the developer's own migration file, never user input, so it goes in as
        // written; a statement cannot be bound as a parameter.
        let node = RawNode::new(AssertSqlSafe(statement.as_str()), Vec::new());
        execute_node(creator, node).await?;
    }
    Ok(())
}

async fn run_raw(
    creator: &QueryCreator,
    fragments: &[&str],
    parameters: Vec<ExpressionNode>,
) -> Result<crate::driver::QueryResult> {
    let fragments = fragments.iter().map(|fragment| (*fragment).to_owned()).collect();
    execute_node(creator, RawNode::from_fragments(fragments, parameters)).await
}

async fn execute_node(creator: &QueryCreator, node: RawNode) -> Result<crate::driver::QueryResult> {
    let context = creator.context();
    let query = context.compiler.compile_query(&RootNode::Raw(node), QueryId::new())?;
    context.execute(&query).await
}

/// The schema an unqualified table is created in, or `None` for a database with no schemas
/// (SQLite). A Postgres session whose `search_path` holds no existing schema gets `""`, which
/// matches no table.
async fn current_schema(creator: &QueryCreator) -> Result<Option<String>> {
    if creator.introspection().get_schemas().await?.is_empty() {
        return Ok(None);
    }
    let rows =
        crate::introspection::query(creator, AssertSqlSafe("select current_schema() as schema"), Vec::new()).await?;
    let schema = rows
        .first()
        .map(|row| row.get::<Option<String>>("schema"))
        .transpose()?;
    Ok(Some(schema.flatten().unwrap_or_default()))
}

fn status_of(migrations: &[Migration], applied: &[Applied]) -> Vec<MigrationStatus> {
    let mut statuses: Vec<MigrationStatus> = migrations
        .iter()
        .map(|migration| {
            let row = applied.iter().find(|row| row.name == migration.name());
            let state = match row {
                None => MigrationState::Pending,
                Some(row) if row.checksum == migration.checksum() => MigrationState::Applied,
                Some(_) => MigrationState::Changed,
            };
            status(migration.name(), migration.version(), state, row)
        })
        .collect();
    statuses.extend(
        applied
            .iter()
            .filter(|row| !migrations.iter().any(|migration| migration.name() == row.name))
            .map(|row| status(&row.name, row.version, MigrationState::Missing, Some(row))),
    );
    statuses.sort_by(|a, b| a.version.cmp(&b.version).then_with(|| a.name.cmp(&b.name)));
    statuses
}

fn status(name: &str, version: u64, state: MigrationState, row: Option<&Applied>) -> MigrationStatus {
    MigrationStatus {
        name: name.to_owned(),
        version,
        state,
        batch: row.map(|row| row.batch),
        executed_at: row.map(|row| row.executed_at.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialect::sqlite::SqliteDialect;

    #[test]
    fn a_migrator_and_its_operations_cross_threads() {
        fn send<T: Send>(_: &T) {}
        fn send_sync<T: Send + Sync>() {}
        send_sync::<Migrator>();
        let migrator = Migrator::new(&Kiseri::new(SqliteDialect::compile_only()), []);
        send(&migrator.migrate_to_latest());
        send(&migrator.rollback_batch());
        send(&migrator.status());
    }

    #[test]
    fn a_compile_only_dialect_cannot_run_migrations() {
        let migrator = Migrator::new(&Kiseri::new(SqliteDialect::compile_only()), []);
        let outcome = poll_ready(migrator.migrate_to_latest());
        assert!(matches!(outcome, Err(Error::NoDriver)));
    }

    /// Polls a future that never waits on anything, as the no-driver dialect's does.
    fn poll_ready<T>(future: impl std::future::Future<Output = T>) -> T {
        let mut future = std::pin::pin!(future);
        let mut context = std::task::Context::from_waker(std::task::Waker::noop());
        match future.as_mut().poll(&mut context) {
            std::task::Poll::Ready(value) => value,
            std::task::Poll::Pending => panic!("the future waited"),
        }
    }
}
