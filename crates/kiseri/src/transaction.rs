//! Mirrors Kysely's `Transaction`, `TransactionBuilder`, `ControlledTransaction`, and
//! `ControlledTransactionBuilder` in `kysely.ts`, and its `connection()`.
//!
//! One guard owns the connection in every form, and a guard dropped before the transaction ends
//! rolls it back: `Drop` cannot await, so the connection goes back to its driver, which rolls back
//! before anyone else uses it.

use std::ops::Deref;
use std::sync::Arc;

use crate::dialect::{DialectAdapter, SavepointCommand};
use crate::driver::{AccessMode, IsolationLevel, TransactionSettings};
use crate::executor::{Pinned, PinnedGuard, Status};
use crate::operation_node::{ExpressionNode, IdentifierNode, RawNode, RootNode};
use crate::query_builder::QueryContext;
use crate::query_compiler::Clause;
use crate::query_creator::QueryCreator;
use crate::query_id::QueryId;
use crate::{Error, Result};

/// What the error names when an adapter refuses a transaction feature: the adapter has no name of
/// its own, and the query compiler that does is not reachable from a transaction.
const REFUSING_DATABASE: &str = "this database";

/// Fails before any SQL when `settings` set an isolation level the database cannot run.
fn check_settings(adapter: &dyn DialectAdapter, settings: &TransactionSettings) -> Result<()> {
    if settings.isolation_level.is_some() && !adapter.supports_isolation_levels() {
        return Err(Clause::IsolationLevel.unsupported_by(REFUSING_DATABASE));
    }
    Ok(())
}

impl QueryContext {
    pub(crate) fn pinned_to(&self, pinned: &Arc<Pinned>) -> QueryContext {
        QueryContext {
            pinned: Some(Arc::clone(pinned)),
            ..self.clone()
        }
    }
}

/// The transaction a [`Kiseri::transaction`](crate::Kiseri::transaction) closure receives: every
/// query started from it runs on the transaction's connection. It dereferences to
/// [`QueryCreator`], so `trx.select_from("wizard")` reads as on `Kiseri`.
///
/// The closure ends the transaction: `Ok` commits, `Err` rolls back. A builder or stream that
/// outlives the closure returns [`Error::TransactionCommitted`] or [`Error::TransactionAborted`].
///
/// Since v0.1.0.
pub struct Transaction {
    creator: QueryCreator,
}

impl Deref for Transaction {
    type Target = QueryCreator;

    fn deref(&self) -> &QueryCreator {
        &self.creator
    }
}

/// The connection a [`Kiseri::connection`](crate::Kiseri::connection) closure receives: every
/// query started from it runs on that one connection, one at a time. It dereferences to
/// [`QueryCreator`].
///
/// Since v0.1.0.
pub struct Connection {
    creator: QueryCreator,
}

impl Deref for Connection {
    type Target = QueryCreator;

    fn deref(&self) -> &QueryCreator {
        &self.creator
    }
}

impl crate::Kiseri {
    /// Starts a transaction you run in a closure: set its isolation level and access mode on the
    /// builder, then [`execute`](TransactionBuilder::execute) a closure on it. With no setting it
    /// begins with the database's defaults.
    ///
    /// ```no_run
    /// # use kiseri::Kiseri;
    /// # use kiseri_sqlite::SqliteDialect;
    /// # async fn run(db: Kiseri) -> kiseri::Result<()> {
    /// let id = db
    ///     .transaction()
    ///     .execute(async |trx| {
    ///         let harry = trx
    ///             .insert_into("wizard")
    ///             .values([("first_name", "Harry".into()), ("last_name", "Potter".into())])
    ///             .returning("id")
    ///             .execute_take_first_or_throw()
    ///             .await?;
    ///         trx.insert_into("owl").values([("name", "Hedwig".into())]).execute().await?;
    ///         harry.get::<i64>("id")
    ///     })
    ///     .await?;
    /// # let _ = id;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// Since v0.1.0.
    pub fn transaction(&self) -> TransactionBuilder {
        TransactionBuilder {
            context: self.context.clone(),
            settings: TransactionSettings::default(),
        }
    }

    /// Starts a transaction you end yourself: set its isolation level and access mode on the
    /// builder, then `execute` it.
    ///
    /// ```no_run
    /// # use kiseri::{IsolationLevel, Kiseri};
    /// # async fn run(db: Kiseri) -> kiseri::Result<()> {
    /// let trx = db
    ///     .start_transaction()
    ///     .set_isolation_level(IsolationLevel::Serializable)
    ///     .execute()
    ///     .await?;
    /// trx.insert_into("spell").values([("name", "Lumos".into())]).execute().await?;
    /// trx.savepoint("after_lumos").await?;
    /// trx.rollback_to_savepoint("after_lumos").await?;
    /// trx.commit().await?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// Since v0.1.0.
    pub fn start_transaction(&self) -> ControlledTransactionBuilder {
        ControlledTransactionBuilder {
            context: self.context.clone(),
            settings: TransactionSettings::default(),
        }
    }

    /// Runs `callback` on one connection, so its queries share session state (a `set` command, a
    /// temporary table, an advisory lock) and run one at a time. The connection goes back to the
    /// driver when the callback ends.
    ///
    /// ```no_run
    /// # use kiseri::Kiseri;
    /// # async fn run(db: Kiseri) -> kiseri::Result<()> {
    /// let rows = db
    ///     .connection(async |conn| conn.select_from("wizard").select_all().execute().await)
    ///     .await?;
    /// # let _ = rows;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// Since v0.1.0.
    pub async fn connection<F, T, E>(&self, callback: F) -> std::result::Result<T, E>
    where
        F: AsyncFnOnce(&mut Connection) -> std::result::Result<T, E>,
        E: From<Error>,
    {
        let pinned = Pinned::open(&self.context.driver, None).await?;
        let _guard = PinnedGuard(Arc::clone(&pinned));
        let mut connection = Connection {
            creator: QueryCreator::new(self.context.pinned_to(&pinned)),
        };
        let result = callback(&mut connection).await;
        pinned.close().await;
        result
    }
}

/// Sets how a transaction in a closure starts (Kysely's `TransactionBuilder`). Made by
/// [`Kiseri::transaction`](crate::Kiseri::transaction).
///
/// Since v0.1.0.
pub struct TransactionBuilder {
    context: QueryContext,
    settings: TransactionSettings,
}

impl TransactionBuilder {
    /// Sets the isolation level. SQLite ignores it; a database whose adapter has no isolation
    /// levels (DuckDB) fails `execute` with [`Error::UnsupportedClause`] before it begins.
    ///
    /// Since v0.1.0.
    pub fn set_isolation_level(mut self, level: IsolationLevel) -> Self {
        self.settings.isolation_level = Some(level);
        self
    }

    /// Sets the access mode. SQLite ignores it.
    ///
    /// Since v0.1.0.
    pub fn set_access_mode(mut self, mode: AccessMode) -> Self {
        self.settings.access_mode = Some(mode);
        self
    }

    /// Runs `callback` in a transaction: it commits when the callback returns `Ok` and rolls back
    /// when it returns `Err`, and returns the callback's value or error. Errors from beginning or
    /// committing convert into the callback's error type.
    ///
    /// The transaction holds one connection. On SQLite that is the only one, so a query on the
    /// outer `Kiseri` inside the callback waits for it and returns
    /// [`Error::ConnectionBusy`] after the driver's timeout (Kysely hangs forever there); on
    /// Postgres it takes another pooled connection and is outside the transaction. A query whose
    /// future is dropped mid-flight ends the transaction as aborted. Dropping the whole future
    /// rolls back.
    ///
    /// The callback is an async closure, which Rust 1.85 and later accept:
    ///
    /// ```no_run
    /// # use kiseri::{IsolationLevel, Kiseri};
    /// # async fn run(db: Kiseri) -> kiseri::Result<()> {
    /// let spells = db
    ///     .transaction()
    ///     .set_isolation_level(IsolationLevel::RepeatableRead)
    ///     .execute(async |trx| trx.select_from("spell").select_all().execute().await)
    ///     .await?;
    /// # let _ = spells;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// Since v0.1.0.
    pub async fn execute<F, T, E>(self, callback: F) -> std::result::Result<T, E>
    where
        F: AsyncFnOnce(&mut Transaction) -> std::result::Result<T, E>,
        E: From<Error>,
    {
        check_settings(&*self.context.adapter, &self.settings)?;
        let pinned = Pinned::open(&self.context.driver, Some(self.settings)).await?;
        let _guard = PinnedGuard(Arc::clone(&pinned));
        let mut transaction = Transaction {
            creator: QueryCreator::new(self.context.pinned_to(&pinned)),
        };
        let strategy = self.context.cancel_strategy;
        match callback(&mut transaction).await {
            Ok(value) => match pinned.commit(strategy).await {
                Ok(()) => Ok(value),
                Err(error) => {
                    if pinned.status() == Status::Active {
                        let _ = pinned.rollback(strategy).await;
                    }
                    Err(error.into())
                }
            },
            Err(error) => {
                let _ = pinned.rollback(strategy).await;
                Err(error)
            }
        }
    }
}

/// Sets how a [`ControlledTransaction`] starts (Kysely's `ControlledTransactionBuilder`). Made by
/// [`Kiseri::start_transaction`](crate::Kiseri::start_transaction).
///
/// Since v0.1.0.
pub struct ControlledTransactionBuilder {
    context: QueryContext,
    settings: TransactionSettings,
}

impl ControlledTransactionBuilder {
    /// Sets the isolation level. SQLite ignores it; a database whose adapter has no isolation
    /// levels (DuckDB) fails `execute` with [`Error::UnsupportedClause`] before it begins.
    ///
    /// Since v0.1.0.
    pub fn set_isolation_level(mut self, level: IsolationLevel) -> Self {
        self.settings.isolation_level = Some(level);
        self
    }

    /// Sets the access mode. SQLite ignores it.
    ///
    /// Since v0.1.0.
    pub fn set_access_mode(mut self, mode: AccessMode) -> Self {
        self.settings.access_mode = Some(mode);
        self
    }

    /// Takes a connection and begins the transaction on it.
    ///
    /// Since v0.1.0.
    pub async fn execute(self) -> Result<ControlledTransaction> {
        check_settings(&*self.context.adapter, &self.settings)?;
        let pinned = Pinned::open(&self.context.driver, Some(self.settings)).await?;
        let context = self.context.pinned_to(&pinned);
        Ok(ControlledTransaction {
            creator: QueryCreator::new(context.clone()),
            context,
            guard: PinnedGuard(pinned),
        })
    }
}

/// A transaction the caller commits or rolls back (Kysely's `ControlledTransaction`), with
/// savepoints. It dereferences to [`QueryCreator`].
///
/// Using it after `commit` returns [`Error::TransactionCommitted`]; after `rollback`, or after
/// the database aborted it, [`Error::TransactionAborted`]. Dropping it before either rolls the
/// transaction back before its connection is used again, even if a builder made from it is still
/// around.
///
/// `commit` and `rollback` wait for the queries running on the transaction. A stream holds the
/// transaction's connection until it ends or is dropped, so finish or drop it first; awaiting
/// `commit` while holding a stream waits forever. A stream that ends on a database error gives
/// the connection back when it returns `None`, and so does one that stops on a row it cannot
/// decode. Dropping either right after its error, without that last poll, aborts the transaction.
///
/// Since v0.1.0.
pub struct ControlledTransaction {
    creator: QueryCreator,
    context: QueryContext,
    guard: PinnedGuard,
}

impl Deref for ControlledTransaction {
    type Target = QueryCreator;

    fn deref(&self) -> &QueryCreator {
        &self.creator
    }
}

impl ControlledTransaction {
    fn pinned(&self) -> &Arc<Pinned> {
        &self.guard.0
    }

    /// Whether the transaction has been committed.
    ///
    /// Since v0.1.0.
    pub fn is_committed(&self) -> bool {
        self.pinned().status() == Status::Committed
    }

    /// Whether the transaction has been rolled back, or aborted by the database.
    ///
    /// Since v0.1.0.
    pub fn is_rolled_back(&self) -> bool {
        matches!(self.pinned().status(), Status::RolledBack | Status::Aborted)
    }

    /// Commits the transaction and gives its connection back.
    ///
    /// If the database rolled back instead of committing, the transaction is aborted and this
    /// returns [`Error::TransactionAborted`]. Any other error leaves the transaction active, so
    /// `rollback` still works.
    ///
    /// Since v0.1.0.
    pub async fn commit(&self) -> Result<()> {
        self.pinned().commit(self.context.cancel_strategy).await
    }

    /// Rolls the transaction back and gives its connection back, even when the rollback fails.
    ///
    /// Since v0.1.0.
    pub async fn rollback(&self) -> Result<()> {
        self.pinned().rollback(self.context.cancel_strategy).await
    }

    /// Creates a savepoint. The name is quoted as an identifier. A database whose adapter has no
    /// savepoints (DuckDB) fails with [`Error::UnsupportedClause`] before any SQL.
    ///
    /// Since v0.1.0.
    pub async fn savepoint(&self, name: &str) -> Result<()> {
        self.savepoint_command(SavepointCommand::Create, name).await
    }

    /// Rolls back to a savepoint made earlier in this transaction, keeping the savepoint.
    ///
    /// Since v0.1.0.
    pub async fn rollback_to_savepoint(&self, name: &str) -> Result<()> {
        self.savepoint_command(SavepointCommand::RollbackTo, name).await
    }

    /// Releases a savepoint, keeping the changes made since.
    ///
    /// Since v0.1.0.
    pub async fn release_savepoint(&self, name: &str) -> Result<()> {
        self.savepoint_command(SavepointCommand::Release, name).await
    }

    /// Compiles each statement the adapter names for `command` plus the quoted name, as Kysely's
    /// `parseSavepointCommand` does, so the name cannot carry SQL, and sends them in order. A
    /// database with no statement for the command sends nothing.
    async fn savepoint_command(&self, command: SavepointCommand, name: &str) -> Result<()> {
        if !self.context.adapter.supports_savepoints() {
            return Err(Clause::Savepoint.unsupported_by(REFUSING_DATABASE));
        }
        for statement in self.context.adapter.savepoint_statements(command) {
            let node = RawNode::from_fragments(
                vec![(*statement).to_owned(), String::new()],
                vec![ExpressionNode::Identifier(IdentifierNode { name: name.to_owned() })],
            );
            let query = self
                .context
                .compiler
                .compile_query(&RootNode::Raw(node), QueryId::new())?;
            self.context.execute(&query).await?;
        }
        Ok(())
    }
}
