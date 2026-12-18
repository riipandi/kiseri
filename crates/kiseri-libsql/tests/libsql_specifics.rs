//! What belongs to the remote libSQL driver alone: the pool, the timeouts, a stream the server
//! forgets, and the checks that need no server. The tests that need one run against the server of
//! `just test-libsql` and are ignored by default.

mod common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use kiseri::driver::{BoxFuture, DatabaseConnection, Driver};
use kiseri::migration::{Migration, MigrationError, Migrator};
use kiseri::{Error, Kiseri, QueryCreator};
use kiseri_libsql::{LibsqlDialect, LibsqlDriver};

use common::{Namespace, builder, raw, run, seeded, seeded_with};

const NEEDS_SERVER: &str = "needs the libsql server of `just test-libsql`";

async fn count(connection: &mut dyn DatabaseConnection, sql: &'static str) -> i64 {
    let result = connection.execute_query(&raw(sql)).await.unwrap();
    result.rows[0].get::<i64>("n").unwrap()
}

#[tokio::test]
#[ignore = "needs the libsql server of `just test-libsql`"]
async fn a_connection_idle_past_the_servers_limit_still_works() {
    let _ = NEEDS_SERVER;
    let fixture = seeded().await;
    // A read leaves a baton on the stream, which the server forgets after 10 seconds.
    let mut connection = fixture.driver.acquire_connection().await.unwrap();
    assert_eq!(count(connection.as_mut(), "select count(*) as n from house").await, 4);
    fixture.driver.release_connection(connection).await.unwrap();

    tokio::time::sleep(Duration::from_secs(11)).await;

    let mut connection = fixture.driver.acquire_connection().await.unwrap();
    assert_eq!(count(connection.as_mut(), "select count(*) as n from house").await, 4);
    fixture.driver.release_connection(connection).await.unwrap();
}

#[tokio::test]
#[ignore = "needs the libsql server of `just test-libsql`"]
async fn a_stream_the_server_expired_fails_and_the_connection_is_not_reused() {
    let fixture = seeded().await;
    let mut connection = fixture.driver.acquire_connection().await.unwrap();
    assert_eq!(count(connection.as_mut(), "select count(*) as n from house").await, 4);
    // The caller keeps the connection past the server's limit, so no reset runs.
    tokio::time::sleep(Duration::from_secs(11)).await;
    let error = connection
        .execute_query(&raw("select count(*) as n from house"))
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Driver(_)), "{error:?}");
    fixture.driver.release_connection(connection).await.unwrap();

    // The pool gave the broken connection up and opens a fresh one.
    let mut connection = fixture.driver.acquire_connection().await.unwrap();
    assert_eq!(count(connection.as_mut(), "select count(*) as n from house").await, 4);
}

#[tokio::test]
#[ignore = "needs the libsql server of `just test-libsql`"]
async fn a_transaction_the_server_ended_is_aborted() {
    let fixture = seeded().await;
    let mut connection = fixture.driver.acquire_connection().await.unwrap();
    connection.begin_transaction(Default::default()).await.unwrap();
    connection
        .execute_query(&raw("insert into house (id, name) values (100, 'Beauxbatons')"))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_secs(11)).await;
    let error = connection.commit_transaction().await.unwrap_err();
    assert!(matches!(error, Error::TransactionAborted), "{error:?}");
    fixture.driver.release_connection(connection).await.unwrap();

    let mut connection = fixture.driver.acquire_connection().await.unwrap();
    assert_eq!(
        count(connection.as_mut(), "select count(*) as n from house where id = 100").await,
        0
    );
}

#[tokio::test]
#[ignore = "needs the libsql server of `just test-libsql`"]
async fn a_busy_pool_fails_the_waiting_caller_with_connection_busy() {
    let fixture = seeded_with(|builder| builder.max_size(2).wait_timeout(Duration::from_millis(300))).await;
    let first = fixture.driver.acquire_connection().await.unwrap();
    let second = fixture.driver.acquire_connection().await.unwrap();
    let started = Instant::now();
    let third = fixture.driver.acquire_connection().await;
    assert!(matches!(third, Err(Error::ConnectionBusy)));
    assert!(started.elapsed() >= Duration::from_millis(250));
    // A freed connection serves the next caller.
    fixture.driver.release_connection(first).await.unwrap();
    let again = fixture.driver.acquire_connection().await.unwrap();
    fixture.driver.release_connection(again).await.unwrap();
    fixture.driver.release_connection(second).await.unwrap();
}

#[tokio::test]
#[ignore = "needs the libsql server of `just test-libsql`"]
async fn a_request_past_its_timeout_fails_and_the_pool_recovers() {
    let fixture = seeded_with(|builder| builder.request_timeout(Duration::from_millis(500))).await;
    let started = Instant::now();
    let mut connection = fixture.driver.acquire_connection().await.unwrap();
    let error = connection
        .execute_query(&raw(
            "with recursive c(x) as (select 1 union all select x + 1 from c) select count(*) as n from c",
        ))
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Driver(_)), "{error:?}");
    assert!(error.to_string().contains("did not finish within"), "{error}");
    assert!(started.elapsed() < Duration::from_secs(5));

    fixture.driver.release_connection(connection).await.unwrap();
    let rows = fixture.db.select_from("house").select_all().execute().await.unwrap();
    assert_eq!(rows.len(), 4);
}

#[tokio::test]
#[ignore = "needs the libsql server of `just test-libsql`"]
async fn a_server_that_cannot_be_reached_fails_the_first_request_without_echoing_the_token() {
    let token = "a-token-nobody-should-see";
    let driver = LibsqlDriver::connect("http://127.0.0.1:1", token).await.unwrap();
    let mut connection = driver.acquire_connection().await.unwrap();
    let error = connection.execute_query(&raw("select 1")).await.unwrap_err();
    assert!(matches!(error, Error::Driver(_)), "{error:?}");
    assert!(!format!("{error:?} {error}").contains(token));
}

#[tokio::test]
#[ignore = "needs the libsql server of `just test-libsql`"]
async fn a_text_with_a_second_statement_is_refused_and_the_connection_stays() {
    let fixture = seeded().await;
    let mut connection = fixture.driver.acquire_connection().await.unwrap();
    let error = connection
        .execute_query(&raw("select 1 as n; select 2 as n"))
        .await
        .unwrap_err();
    assert!(error.to_string().contains("Multiple statements"), "{error}");
    assert_eq!(count(connection.as_mut(), "select count(*) as n from house").await, 4);
}

#[tokio::test]
async fn the_builders_debug_output_leaves_the_token_and_the_url_out() {
    let text = format!(
        "{:?}",
        LibsqlDriver::builder("http://secret-host.example:8080").auth_token("secret-token")
    );
    assert!(!text.contains("secret"), "{text}");
}

#[tokio::test]
async fn a_url_that_needs_tls_is_refused_with_the_way_out() {
    for url in ["https://hogwarts.example", "libsql://hogwarts.example"] {
        let error = LibsqlDriver::connect(url, "token").await.unwrap_err();
        assert!(error.to_string().contains("with_database"), "{error}");
        assert!(!error.to_string().contains("token"));
    }
}

#[tokio::test]
async fn a_pool_of_zero_is_refused() {
    let error = LibsqlDriver::builder("http://127.0.0.1:8080")
        .max_size(0)
        .build()
        .await
        .unwrap_err();
    assert!(error.to_string().contains("max_size"), "{error}");
}

#[tokio::test]
#[ignore = "needs the libsql server of `just test-libsql`"]
async fn a_namespace_isolates_its_tables() {
    let (first, second) = (Namespace::create(), Namespace::create());
    let a = builder(&first.0).await.build().await.unwrap();
    let b = builder(&second.0).await.build().await.unwrap();
    let mut connection = a.acquire_connection().await.unwrap();
    connection
        .execute_query(&raw("create table owl (id integer)"))
        .await
        .unwrap();
    a.release_connection(connection).await.unwrap();
    let mut connection = b.acquire_connection().await.unwrap();
    let error = connection.execute_query(&raw("select * from owl")).await.unwrap_err();
    assert!(matches!(error, Error::Database(_)), "{error:?}");
}

fn owl() -> Migration {
    Migration::sql(
        "00000001_create_owl_table.sql",
        "-- +kiseri-up\ncreate table owl (id integer primary key, name text not null);\n",
    )
}

async fn owl_exists(driver: &LibsqlDriver) -> bool {
    let mut connection = driver.acquire_connection().await.unwrap();
    let n = count(
        connection.as_mut(),
        "select count(*) as n from sqlite_schema where name = 'owl'",
    )
    .await;
    driver.release_connection(connection).await.unwrap();
    n == 1
}

#[tokio::test]
#[ignore = "needs the libsql server of `just test-libsql`"]
async fn a_migrator_waits_for_a_held_lock_and_runs_after_its_release() {
    let fixture = seeded().await;
    run(
        &fixture.driver,
        &[
            "create table kiseri_migration_lock (id integer primary key, locked_at integer not null, locked_by text)",
            "insert into kiseri_migration_lock (id, locked_at) values (1, unixepoch())",
        ],
    )
    .await
    .unwrap();

    let migrator = Migrator::new(&fixture.db, [owl()]);
    let release = async {
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert!(!owl_exists(&fixture.driver).await, "the migrator ran while the lock was held");
        run(
            &fixture.driver,
            &["update kiseri_migration_lock set locked_at = 0 where id = 1"],
        )
        .await
        .unwrap();
    };
    let (results, ()) = tokio::join!(migrator.migrate_to_latest(), release);

    assert_eq!(results.unwrap().len(), 1);
    assert!(owl_exists(&fixture.driver).await);
}

#[tokio::test]
#[ignore = "needs the libsql server of `just test-libsql`"]
async fn a_lock_older_than_the_timeout_is_taken_over() {
    let fixture = seeded().await;
    // A run that died two hours ago left its lock behind.
    run(
        &fixture.driver,
        &[
            "create table kiseri_migration_lock (id integer primary key, locked_at integer not null, locked_by text)",
            "insert into kiseri_migration_lock (id, locked_at) values (1, unixepoch() - 7200)",
        ],
    )
    .await
    .unwrap();

    let started = Instant::now();
    let results = Migrator::new(&fixture.db, [owl()]).migrate_to_latest().await.unwrap();

    assert_eq!(results.len(), 1);
    assert!(started.elapsed() < Duration::from_secs(5));
    // The run released the lock it took.
    let mut connection = fixture.driver.acquire_connection().await.unwrap();
    assert_eq!(
        count(
            connection.as_mut(),
            "select count(*) as n from kiseri_migration_lock where locked_at = 0"
        )
        .await,
        1
    );
    fixture.driver.release_connection(connection).await.unwrap();
}

static FIRST_RUNNING: AtomicBool = AtomicBool::new(false);
static FIRST_MAY_END: AtomicBool = AtomicBool::new(false);
static FIRST_DONE: AtomicBool = AtomicBool::new(false);
static SECOND_RUNNING: AtomicBool = AtomicBool::new(false);
static SECOND_MAY_END: AtomicBool = AtomicBool::new(false);

async fn wait_for(flag: &AtomicBool) {
    let started = Instant::now();
    while !flag.load(Ordering::SeqCst) {
        assert!(started.elapsed() < Duration::from_secs(30), "a gate never opened");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// A migration body that holds the lock until the test lets it end.
fn hold_first(_: &QueryCreator) -> BoxFuture<'_, kiseri::Result<()>> {
    Box::pin(async {
        FIRST_RUNNING.store(true, Ordering::SeqCst);
        wait_for(&FIRST_MAY_END).await;
        Ok(())
    })
}

fn hold_second(_: &QueryCreator) -> BoxFuture<'_, kiseri::Result<()>> {
    Box::pin(async {
        SECOND_RUNNING.store(true, Ordering::SeqCst);
        wait_for(&SECOND_MAY_END).await;
        Ok(())
    })
}

async fn lock_row(driver: &LibsqlDriver) -> (i64, Option<String>) {
    let mut connection = driver.acquire_connection().await.unwrap();
    let result = connection
        .execute_query(&raw("select locked_at, locked_by from kiseri_migration_lock where id = 1"))
        .await
        .unwrap();
    driver.release_connection(connection).await.unwrap();
    let row = &result.rows[0];
    (
        row.get::<i64>("locked_at").unwrap(),
        row.get::<Option<String>>("locked_by").unwrap(),
    )
}

fn create_owl_second() -> Migration {
    Migration::sql(
        "00000002_create_owl_table.sql",
        "-- +kiseri-up\ncreate table owl (id integer primary key, name text not null);\n",
    )
}

#[tokio::test]
#[ignore = "needs the libsql server of `just test-libsql`"]
async fn a_run_whose_lease_was_taken_over_stops_at_its_next_migration_and_leaves_the_new_owners_lock() {
    // Two migrators each pin a connection, and the test reads the lock row on a third.
    let fixture = seeded_with(|builder| builder.max_size(3)).await;
    // Another process: its own dialect.
    let other = Kiseri::new(LibsqlDialect::new(fixture.driver.clone()));
    let first = Migrator::new(
        &fixture.db,
        [
            Migration::rust("00000001_hold_first.rs", "first", hold_first).transaction(false),
            create_owl_second(),
        ],
    );
    let second = Migrator::new(
        &other,
        [Migration::rust("00000003_hold_second.rs", "second", hold_second).transaction(false)],
    );

    let first_run = async {
        let results = first.migrate_to_latest().await;
        FIRST_DONE.store(true, Ordering::SeqCst);
        results
    };
    let second_run = async {
        wait_for(&FIRST_RUNNING).await;
        let (_, first_owner) = lock_row(&fixture.driver).await;
        assert!(first_owner.is_some_and(|owner| owner.len() == 32));
        // The first run stalled past its lease, so the second takes the lock over.
        run(
            &fixture.driver,
            &["update kiseri_migration_lock set locked_at = unixepoch() - 61"],
        )
        .await
        .unwrap();
        second.migrate_to_latest().await
    };
    let control = async {
        wait_for(&SECOND_RUNNING).await;
        let (_, second_owner) = lock_row(&fixture.driver).await;
        FIRST_MAY_END.store(true, Ordering::SeqCst);
        // The first run ends and releases, while the second still holds the lock.
        wait_for(&FIRST_DONE).await;
        let (locked_at, owner) = lock_row(&fixture.driver).await;
        assert!(locked_at > 0, "the first run freed the lock of the second");
        assert_eq!(owner, second_owner);
        SECOND_MAY_END.store(true, Ordering::SeqCst);
    };
    let (first_results, second_results, ()) = tokio::join!(first_run, second_run, control);

    let Err(Error::Migration(failure)) = first_results else {
        panic!("the first run finished");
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
    assert_eq!(migration, "00000002_create_owl_table");
    assert!(matches!(&**cause, Error::Migration(lost) if matches!(**lost, MigrationError::LockLost)));
    assert_eq!(completed.len(), 1);
    second_results.unwrap();
    assert!(!owl_exists(&fixture.driver).await, "the run that lost its lock ran a migration");
    let mut connection = fixture.driver.acquire_connection().await.unwrap();
    assert_eq!(
        count(
            connection.as_mut(),
            "select count(*) as n from kiseri_migration where name = '00000001_hold_first'"
        )
        .await,
        1,
        "the migration the first run finished stays recorded"
    );
    fixture.driver.release_connection(connection).await.unwrap();
    assert_eq!(lock_row(&fixture.driver).await, (0, None));
}

#[tokio::test]
#[ignore = "needs the libsql server of `just test-libsql`"]
async fn a_lease_that_is_still_valid_is_respected_and_one_that_lapsed_is_not() {
    let fixture = seeded().await;
    run(
        &fixture.driver,
        &[
            "create table kiseri_migration_lock (id integer primary key, locked_at integer not null, locked_by text)",
            "insert into kiseri_migration_lock (id, locked_at, locked_by) values (1, unixepoch() - 30, 'Gellert Grindelwald')",
        ],
    )
    .await
    .unwrap();

    // Thirty seconds into a 60 second lease: the migrator waits and touches nothing.
    let migrator = Migrator::new(&fixture.db, [owl()]);
    let waited = tokio::time::timeout(Duration::from_secs(2), migrator.migrate_to_latest()).await;
    assert!(waited.is_err(), "the migrator did not wait");
    assert!(!owl_exists(&fixture.driver).await);
    let (_, owner) = lock_row(&fixture.driver).await;
    assert_eq!(owner.as_deref(), Some("Gellert Grindelwald"));

    run(
        &fixture.driver,
        &["update kiseri_migration_lock set locked_at = unixepoch() - 61"],
    )
    .await
    .unwrap();
    assert_eq!(migrator.migrate_to_latest().await.unwrap().len(), 1);
    assert_eq!(lock_row(&fixture.driver).await, (0, None));
}

static SLOW_RUNNING: AtomicBool = AtomicBool::new(false);

/// A transaction that stays open longer than the 5 seconds after which the server gives its write
/// slot to any connection that writes.
fn slow_transaction(db: &QueryCreator) -> BoxFuture<'_, kiseri::Result<()>> {
    Box::pin(async move {
        db.schema()
            .create_table("broom")
            .add_column("name", "text")
            .execute()
            .await?;
        SLOW_RUNNING.store(true, Ordering::SeqCst);
        tokio::time::sleep(Duration::from_secs(7)).await;
        Ok(())
    })
}

#[tokio::test]
#[ignore = "needs the libsql server of `just test-libsql`"]
async fn a_waiting_migrator_does_not_abort_a_migration_transaction_that_runs_long() {
    let fixture = seeded_with(|builder| builder.max_size(3)).await;
    let other = Kiseri::new(LibsqlDialect::new(fixture.driver.clone()));
    let migrations = || [Migration::rust("00000001_create_broom.rs", "broom", slow_transaction)];
    let first = Migrator::new(&fixture.db, migrations());
    let second = Migrator::new(&other, migrations());

    let waiting = async {
        wait_for(&SLOW_RUNNING).await;
        // It polls for the lock while the first run's transaction is open: reads only.
        second.migrate_to_latest().await
    };
    let (first_results, second_results) = tokio::join!(first.migrate_to_latest(), waiting);

    assert_eq!(first_results.unwrap().len(), 1);
    assert!(second_results.unwrap().is_empty(), "the second run found the migration applied");
}
