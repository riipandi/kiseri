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
use crate::dialect::MigrationLock;
use crate::executor::{Pinned, PinnedGuard};
use crate::operation_node::{
    AliasNode, CastNode, DataTypeNode, DeleteQueryNode, ExpressionNode, FromNode, InsertQueryNode, OrderByItemNode,
    OrderByNode, RawNode, RootNode, SelectQueryNode, SelectionNode, SelectionNodeChild, ValueListNode, ValuesItemNode,
    ValuesNode, WhereNode,
};
use crate::parser::reference_parser::{parse_column_name, parse_string_reference};
use crate::parser::table_parser::parse_table;
use crate::parser::value_parser::parse_value;
use crate::parser::{binary_operation_parser::parse_value_comparison, identifier};
use crate::query_builder::QueryContext;
use crate::query_creator::QueryCreator;
use crate::query_id::QueryId;
use crate::sql::AssertSqlSafe;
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
/// migration that opts out (`-- +kiseri-no-transaction`, `Migration::transaction(false)`) runs
/// on its own, and a database that cannot roll DDL back runs every migration that way.
///
/// A batch is every migration one run applied: [`rollback_batch`](Self::rollback_batch) undoes
/// the last one. Operations return what ran; the first failure stops the run and comes back as
/// [`MigrationError::Failed`], which holds the results before it.
///
/// The lock needs a database session of its own, so on a driver behind a transaction pooler
/// ([`Driver::keeps_session`](crate::driver::Driver::keeps_session) is false) every operation but
/// [`status`](Self::status) fails with [`MigrationError::NoSession`] and sends nothing, unless the
/// dialect's lock lives outside a session
/// ([`migration_lock_needs_session`](crate::dialect::DialectAdapter::migration_lock_needs_session)).
///
/// ```no_run
/// use kiseri::Kiseri;
/// use kiseri::migration::{Migration, Migrator};
///
/// # async fn run(db: Kiseri) -> kiseri::Result<()> {
/// let migrations = [Migration::sql(
///     "00000001_create_wizard_table.sql",
///     "-- +kiseri-up\n\
///      create table wizard (id integer primary key, first_name text not null);\n\
///      -- +kiseri-down\n\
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
        let context = &self.db.context;
        if context.adapter.migration_lock_needs_session() && !context.driver.keeps_session() {
            return Err(MigrationError::NoSession.into());
        }
        let (creator, pinned) = self.pin().await?;
        let _guard = PinnedGuard(Arc::clone(&pinned));
        let adapter = Arc::clone(&self.db.context.adapter);

        let mut held = HeldLock(Some(Arc::clone(&pinned)));
        let lock = match adapter.acquire_migration_lock(&creator).await {
            Ok(lock) => lock,
            Err(error) => {
                // The lock may be taken even though reading its answer failed.
                held.0 = None;
                pinned.kill_session();
                return Err(error);
            }
        };
        let outcome = self.run_locked(&creator, &pinned, &lock, &migrations, operation).await;
        let released = adapter.release_migration_lock(&creator, lock).await;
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
        lock: &MigrationLock,
        migrations: &[Migration],
        operation: Operation,
    ) -> Result<Vec<MigrationResult>> {
        self.ensure_table(creator).await?;
        let applied = self.read_applied(creator).await?;
        let steps = self.plan(migrations, &applied, &operation)?;
        self.execute(creator, pinned, lock, steps).await
    }

    async fn ensure_table(&self, creator: &QueryCreator) -> Result<()> {
        // The other statements on the table are written whole, so a plugin must not rewrite this
        // one either.
        let table = QueryCreator::new(creator.context().without_plugins())
            .schema()
            .create_table(&self.table);
        // A database with no `create table if not exists` is asked first; the migration lock
        // is held, so no other run can create the table between the question and the statement.
        let table = if creator.context().adapter.supports_create_if_not_exists() {
            table.if_not_exists()
        } else if self.table_exists(creator).await? {
            return Ok(());
        } else {
            table
        };
        table
            .add_column_with("name", "varchar(255)", |col| col.primary_key())
            .add_column_with("version", "bigint", |col| col.not_null())
            .add_column_with("batch", "integer", |col| col.not_null())
            .add_column_with("checksum", "varchar(64)", |col| col.not_null())
            .add_column_with("executed_at", "timestamp", |col| col.not_null())
            .add_column_with("execution_time_ms", "integer", |col| col.not_null())
            .execute()
            .await
    }

    /// The applied migrations in the order they ran: by batch, then by version.
    async fn read_applied(&self, creator: &QueryCreator) -> Result<Vec<Applied>> {
        let table = ExpressionNode::Table(parse_table(&self.table)?);
        let reference = |name: &str| parse_string_reference(name);
        let selection = |name: &str| {
            Ok::<_, Error>(SelectionNode {
                selection: SelectionNodeChild::Reference(reference(name)?),
            })
        };
        // The column is read as text so the row decodes the same on every database; the type the
        // cast names is the compiler's to spell.
        let executed_at = SelectionNode {
            selection: SelectionNodeChild::Alias(AliasNode {
                node: Box::new(ExpressionNode::Cast(CastNode {
                    node: Box::new(ExpressionNode::Reference(reference("executed_at")?)),
                    data_type: Box::new(ExpressionNode::DataType(DataTypeNode::new("text")?)),
                })),
                alias: identifier("executed_at"),
            }),
        };
        let order = |name: &str| {
            Ok::<_, Error>(OrderByItemNode {
                order_by: ExpressionNode::Reference(reference(name)?),
                direction: None,
            })
        };
        let query = SelectQueryNode {
            with: None,
            from: Some(FromNode { froms: vec![table] }),
            distinct_on: Vec::new(),
            front_modifiers: Vec::new(),
            selections: vec![
                selection("name")?,
                selection("version")?,
                selection("batch")?,
                selection("checksum")?,
                executed_at,
            ],
            joins: Vec::new(),
            group_by: None,
            set_operations: Vec::new(),
            order_by: Some(OrderByNode {
                items: vec![order("batch")?, order("version")?],
            }),
            where_: None,
            limit: None,
            offset: None,
            having: None,
            end_modifiers: Vec::new(),
            raw_end_modifiers: Vec::new(),
            explain: None,
        };
        let result = execute_node(creator, RootNode::Select(Box::new(query))).await?;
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
    async fn read_status_rows(&self, creator: &QueryCreator) -> Result<Vec<Applied>> {
        if self.table_exists(creator).await? {
            self.read_applied(creator).await
        } else {
            Ok(Vec::new())
        }
    }

    /// Whether the migration table exists, looked up by name and schema through the introspector.
    ///
    /// A name with no schema is looked up where `ensure_table` would create it: the connection's
    /// current schema. Matching any schema would find another schema's table, which the unqualified
    /// read does not resolve to.
    async fn table_exists(&self, creator: &QueryCreator) -> Result<bool> {
        let wanted = parse_table(&self.table)?.table;
        let schema = match &wanted.schema {
            Some(schema) => Some(schema.name.clone()),
            None => current_schema(creator).await?,
        };
        let tables = creator
            .introspection()
            .get_tables_with(crate::introspection::DatabaseMetadataOptions {
                with_internal_tables: true,
                ..Default::default()
            })
            .await?;
        Ok(tables.iter().any(|table| {
            table.name == wanted.identifier.name
                && schema
                    .as_ref()
                    .is_none_or(|schema| table.schema.as_ref() == Some(schema))
        }))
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
        lock: &MigrationLock,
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
            match self.run_step(creator, pinned, lock, &step, transactional).await {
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
    /// migration allow it, after the adapter confirms the run still holds the lock. Returns how long the migration itself took.
    async fn run_step(
        &self,
        creator: &QueryCreator,
        pinned: &Arc<Pinned>,
        lock: &MigrationLock,
        step: &Step<'_>,
        transactional: bool,
    ) -> Result<Duration> {
        let strategy = CancelStrategy::KillSession;
        let in_transaction = transactional && step.migration.uses_transaction();
        if in_transaction {
            pinned.begin_in_place(strategy).await?;
        }
        let outcome = async {
            // The first statement of the migration, so inside its transaction: a lost lock stops
            // the run before the migration, and the check commits or rolls back with it.
            self.db.context.adapter.renew_migration_lock(creator, lock).await?;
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
        let table = parse_table(&self.table)?;
        let migration = step.migration;
        let root = match step.direction {
            MigrationDirection::Up => {
                // `integer` is 32 bits on Postgres; a migration that long saturates.
                let millis = i64::from(i32::try_from(elapsed.as_millis()).unwrap_or(i32::MAX));
                let columns = [
                    "name",
                    "version",
                    "batch",
                    "checksum",
                    "executed_at",
                    "execution_time_ms",
                ];
                let values = vec![
                    parse_value(migration.name()),
                    // INVARIANT: a version is at most `i64::MAX`, checked when the file name parses.
                    parse_value(Value::I64(migration.version() as i64)),
                    parse_value(Value::I64(i64::from(step.batch))),
                    parse_value(migration.checksum()),
                    ExpressionNode::Raw(RawNode::new(AssertSqlSafe("current_timestamp"), Vec::new())),
                    parse_value(Value::I64(millis)),
                ];
                RootNode::Insert(Box::new(InsertQueryNode {
                    with: None,
                    into: Some(table),
                    columns: columns.map(parse_column_name).to_vec(),
                    values: Some(ValuesNode {
                        values: vec![ValuesItemNode::ValueList(ValueListNode { values })],
                    }),
                    expression: None,
                    on_conflict: None,
                    on_duplicate_key: None,
                    or_action: None,
                    ignore: false,
                    replace: false,
                    returning: None,
                    default_values: false,
                    end_modifiers: Vec::new(),
                    explain: None,
                }))
            }
            MigrationDirection::Down => RootNode::Delete(Box::new(DeleteQueryNode {
                with: None,
                from: FromNode {
                    froms: vec![ExpressionNode::Table(table)],
                },
                using: None,
                joins: Vec::new(),
                where_: Some(WhereNode {
                    where_: parse_value_comparison("name", "=", migration.name())?,
                }),
                returning: None,
                order_by: None,
                limit: None,
                end_modifiers: Vec::new(),
                explain: None,
            })),
        };
        execute_node(creator, root).await.map(drop)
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
pub(super) async fn run_sql(creator: &QueryCreator, statements: &[String]) -> Result<()> {
    for statement in statements {
        // The text is the developer's own migration file, never user input, so it goes in as
        // written; a statement cannot be bound as a parameter.
        let node = RawNode::new(AssertSqlSafe(statement.as_str()), Vec::new());
        execute_node(creator, RootNode::Raw(node)).await?;
    }
    Ok(())
}

async fn execute_node(creator: &QueryCreator, root: RootNode) -> Result<crate::driver::QueryResult> {
    let context = creator.context();
    let query = context.compiler.compile_query(&root, QueryId::new())?;
    context.execute(&query).await
}

/// The schema an unqualified table is created in, or `None` for a database with no schemas
/// (SQLite). A Postgres session whose `search_path` holds no existing schema gets `""`, which
/// matches no table.
async fn current_schema(creator: &QueryCreator) -> Result<Option<String>> {
    if creator.introspection().get_schemas().await?.is_empty() {
        return Ok(None);
    }
    // Written whole, like the other statements on the table: a plugin must not rewrite it.
    let query = creator.context().adapter.current_schema_query();
    let rows = crate::introspection::query(creator, AssertSqlSafe(query), Vec::new()).await?;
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
