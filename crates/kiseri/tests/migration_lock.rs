//! How a migrator drives the lock methods of a `DialectAdapter`: acquire once, renew as the first
//! statement of each migration inside its transaction, release last, over a driver that records
//! what reaches it.

mod common;

use std::sync::{Arc, Mutex};

use kiseri::dialect::{Dialect, DialectAdapter, MigrationLock};
use kiseri::driver::{BoxFuture, DatabaseConnection, Driver, QueryResult, TransactionSettings};
use kiseri::introspection::{DatabaseIntrospector, query};
use kiseri::migration::{Migration, MigrationError, Migrator};
use kiseri::query_compiler::QueryCompiler;
use kiseri::sql::AssertSqlSafe;
use kiseri::{CompiledQuery, Error, Kiseri, QueryCreator, Result};
use kiseri_sqlite::SqliteDialect;

use common::block_on;

#[derive(Default)]
struct Events(Mutex<Vec<String>>);

impl Events {
    fn push(&self, event: impl Into<String>) {
        self.0.lock().unwrap().push(event.into());
    }

    fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
}

struct FakeDriver {
    events: Arc<Events>,
    keeps_session: bool,
}

struct FakeConnection(Arc<Events>);

impl Driver for FakeDriver {
    fn acquire_connection(&self) -> BoxFuture<'_, Result<Box<dyn DatabaseConnection>>> {
        self.events.push("connect");
        let connection = FakeConnection(Arc::clone(&self.events));
        Box::pin(async move { Ok(Box::new(connection) as Box<dyn DatabaseConnection>) })
    }

    fn release_connection(&self, connection: Box<dyn DatabaseConnection>) -> BoxFuture<'_, Result<()>> {
        drop(connection);
        Box::pin(async { Ok(()) })
    }

    fn keeps_session(&self) -> bool {
        self.keeps_session
    }
}

impl DatabaseConnection for FakeConnection {
    fn execute_query<'a>(&'a mut self, query: &'a CompiledQuery) -> BoxFuture<'a, Result<QueryResult>> {
        // Only the statements this test names; the migrator's own bookkeeping stays out.
        if query.sql.starts_with("select 'lock") || query.sql.contains("wizard") || query.sql.contains("spell") {
            self.0.push(format!("sql {}", query.sql));
        }
        Box::pin(async { Ok(QueryResult::default()) })
    }

    fn stream_query<'a>(
        &'a mut self,
        _: &'a CompiledQuery,
        _: usize,
    ) -> kiseri::driver::BoxStream<'a, Result<QueryResult>> {
        Box::pin(Empty)
    }

    fn begin_transaction(&mut self, _: TransactionSettings) -> BoxFuture<'_, Result<()>> {
        self.0.push("begin");
        Box::pin(async { Ok(()) })
    }

    fn commit_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        self.0.push("commit");
        Box::pin(async { Ok(()) })
    }

    fn rollback_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        self.0.push("rollback");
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

/// An adapter that keeps a counter as its lock state and loses the lock at renewal number
/// `lose_at` (counted from 1), when it is set.
struct RecordingAdapter {
    events: Arc<Events>,
    lose_at: Option<usize>,
    transactional: bool,
    lock_needs_session: bool,
}

struct Owner(&'static str);

impl DialectAdapter for RecordingAdapter {
    fn supports_transactional_ddl(&self) -> bool {
        self.transactional
    }

    fn migration_lock_needs_session(&self) -> bool {
        self.lock_needs_session
    }

    fn acquire_migration_lock<'a>(&'a self, db: &'a QueryCreator) -> BoxFuture<'a, Result<MigrationLock>> {
        Box::pin(async move {
            query(db, AssertSqlSafe("select 'lock acquire'"), Vec::new()).await?;
            Ok(MigrationLock::new(Owner("Minerva McGonagall")))
        })
    }

    fn renew_migration_lock<'a>(&'a self, db: &'a QueryCreator, lock: &'a MigrationLock) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            assert_eq!(lock.state::<Owner>().map(|owner| owner.0), Some("Minerva McGonagall"));
            let renewals = self.events.0.lock().unwrap().iter().filter(|e| *e == "renew").count() + 1;
            self.events.push("renew");
            if self.lose_at == Some(renewals) {
                return Err(MigrationError::LockLost.into());
            }
            query(db, AssertSqlSafe("select 'lock renew'"), Vec::new())
                .await
                .map(drop)
        })
    }

    fn release_migration_lock<'a>(&'a self, db: &'a QueryCreator, lock: MigrationLock) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            assert_eq!(lock.state::<Owner>().map(|owner| owner.0), Some("Minerva McGonagall"));
            query(db, AssertSqlSafe("select 'lock release'"), Vec::new())
                .await
                .map(drop)
        })
    }
}

struct RecordingDialect {
    events: Arc<Events>,
    lose_at: Option<usize>,
    transactional: bool,
    keeps_session: bool,
    lock_needs_session: bool,
}

impl Dialect for RecordingDialect {
    fn create_query_compiler(&self) -> Arc<dyn QueryCompiler> {
        SqliteDialect::compile_only().create_query_compiler()
    }

    fn create_adapter(&self) -> Arc<dyn DialectAdapter> {
        Arc::new(RecordingAdapter {
            events: Arc::clone(&self.events),
            lose_at: self.lose_at,
            transactional: self.transactional,
            lock_needs_session: self.lock_needs_session,
        })
    }

    fn create_introspector(&self) -> Arc<dyn DatabaseIntrospector> {
        SqliteDialect::compile_only().create_introspector()
    }

    fn create_driver(&self) -> Arc<dyn Driver> {
        Arc::new(FakeDriver {
            events: Arc::clone(&self.events),
            keeps_session: self.keeps_session,
        })
    }
}

fn migrations() -> [Migration; 3] {
    [
        Migration::sql(
            "00000001_create_wizard_table.sql",
            "-- +kiseri-up\ncreate table wizard (id integer);\n",
        ),
        Migration::sql(
            "00000002_create_spell_table.sql",
            "-- +kiseri-up\ncreate table spell (id integer);\n",
        ),
        Migration::sql(
            "00000003_create_house_table.sql",
            "-- +kiseri-up\n-- +kiseri-no-transaction\ncreate table wizard_house (id integer);\n",
        ),
    ]
}

fn migrator(lose_at: Option<usize>, transactional: bool) -> (Migrator, Arc<Events>) {
    let events = Arc::new(Events::default());
    let db = Kiseri::new(RecordingDialect {
        events: Arc::clone(&events),
        lose_at,
        transactional,
        keeps_session: true,
        lock_needs_session: true,
    });
    (Migrator::new(&db, migrations()), events)
}

#[test]
fn the_lock_is_taken_once_renewed_inside_each_migration_and_released_last() {
    let (migrator, events) = migrator(None, true);
    assert_eq!(block_on(migrator.migrate_to_latest()).unwrap().len(), 3);
    let seen: Vec<String> = events.take().into_iter().filter(|event| event != "renew").collect();
    assert_eq!(
        seen,
        [
            "connect",
            "sql select 'lock acquire'",
            // The renewal is the first statement inside each transaction.
            "begin",
            "sql select 'lock renew'",
            "sql create table wizard (id integer);",
            "commit",
            "begin",
            "sql select 'lock renew'",
            "sql create table spell (id integer);",
            "commit",
            // A migration without a transaction is renewed just before it runs.
            "sql select 'lock renew'",
            "sql create table wizard_house (id integer);",
            "sql select 'lock release'",
        ]
    );
}

#[test]
fn a_lost_lock_stops_the_run_before_the_migration_and_keeps_the_earlier_ones() {
    let (migrator, events) = migrator(Some(2), true);
    let Err(Error::Migration(failure)) = block_on(migrator.migrate_to_latest()) else {
        panic!("the run did not fail");
    };
    let MigrationError::Failed {
        migration,
        cause,
        completed,
        ..
    } = &*failure
    else {
        panic!("{failure:?}");
    };
    assert_eq!(migration, "00000002_create_spell_table");
    assert!(
        matches!(&**cause, Error::Migration(lost) if matches!(**lost, MigrationError::LockLost)),
        "{cause:?}"
    );
    assert_eq!(completed.len(), 1);
    assert_eq!(completed[0].name, "00000001_create_wizard_table");
    let seen = events.take();
    // The second migration's transaction rolls back and its statement never ran.
    assert!(!seen.iter().any(|event| event.contains("create table spell")), "{seen:?}");
    assert_eq!(seen.iter().filter(|event| *event == "rollback").count(), 1);
    // The lock is still released, with the state the acquire made.
    assert_eq!(seen.last().unwrap(), "sql select 'lock release'");
}

#[test]
fn an_adapter_that_overrides_nothing_takes_no_lock_and_never_loses_it() {
    struct Plain;
    impl DialectAdapter for Plain {}
    let db = Kiseri::new(SqliteDialect::compile_only());
    let lock = block_on(Plain.acquire_migration_lock(&db)).unwrap();
    assert!(lock.state::<Owner>().is_none());
    block_on(Plain.renew_migration_lock(&db, &lock)).unwrap();
    block_on(Plain.release_migration_lock(&db, lock)).unwrap();
}

#[test]
fn a_driver_that_does_not_keep_its_session_is_refused_before_it_connects() {
    let events = Arc::new(Events::default());
    let db = Kiseri::new(RecordingDialect {
        events: Arc::clone(&events),
        lose_at: None,
        transactional: true,
        keeps_session: false,
        lock_needs_session: true,
    });
    let migrator = Migrator::new(&db, migrations());
    for outcome in [
        block_on(migrator.migrate_to_latest()),
        block_on(migrator.migrate_up()),
        block_on(migrator.migrate_down(1)),
        block_on(migrator.migrate_to("00000001_create_wizard_table")),
        block_on(migrator.rollback_batch()),
        block_on(migrator.reset()),
    ] {
        assert!(
            matches!(&outcome, Err(Error::Migration(error)) if matches!(**error, MigrationError::NoSession)),
            "{outcome:?}"
        );
    }
    assert_eq!(events.take(), Vec::<String>::new());
    // It takes no lock, so it runs.
    assert_eq!(block_on(migrator.status()).unwrap().len(), 3);
}

#[test]
fn a_lock_outside_a_session_lets_a_driver_without_one_migrate() {
    let events = Arc::new(Events::default());
    let db = Kiseri::new(RecordingDialect {
        events: Arc::clone(&events),
        lose_at: None,
        transactional: false,
        keeps_session: false,
        lock_needs_session: false,
    });
    let migrator = Migrator::new(&db, migrations());
    assert_eq!(block_on(migrator.migrate_to_latest()).unwrap().len(), 3);
    let seen = events.take();
    assert!(seen.iter().any(|event| event == "sql select 'lock acquire'"), "{seen:?}");
    assert_eq!(seen.last().unwrap(), "sql select 'lock release'");
}
