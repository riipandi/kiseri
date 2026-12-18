//! Syncing a local file with a remote Turso database. The tests that need a server run against the
//! sync server of `just test-turso-sync` (`tursodb --sync-dir`), whose address is in
//! `KISERI_TURSO_SYNC_URL`; each one syncs its own database under that address.

#![cfg(feature = "sync")]

mod common;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use kiseri::{Error, Kiseri, sql};
use kiseri_turso::{SqliteDialect, TursoDriver};

use common::block_on;

const NEEDS_SERVER: &str = "needs the sync server of `just test-turso-sync`";

/// Removes the directory that holds a replica's file once the test ends.
struct Directory(PathBuf);

impl Directory {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "kiseri-turso-sync-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The address of a database no other test uses, on the sync server.
fn remote_database() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let server =
        std::env::var("KISERI_TURSO_SYNC_URL").expect("KISERI_TURSO_SYNC_URL is set by `just test-turso-sync`");
    format!(
        "{}/db/kiseri-{}-{}",
        server.trim_end_matches('/'),
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    )
}

fn replica(directory: &Directory, name: &str, remote: &str) -> (TursoDriver, Kiseri) {
    replica_pulling_for(directory, name, remote, Duration::from_secs(30))
}

fn replica_pulling_for(
    directory: &Directory,
    name: &str,
    remote: &str,
    pull_timeout: Duration,
) -> (TursoDriver, Kiseri) {
    let driver = block_on(
        TursoDriver::builder(directory.file(name))
            .sync(remote, "no token needed")
            .pull_timeout(pull_timeout)
            .build(),
    )
    .unwrap();
    let db = Kiseri::new(SqliteDialect::new(driver.clone()));
    (driver, db)
}

fn names(db: &Kiseri) -> Vec<String> {
    block_on(db.select_from("wizard").select("name").order_by("id").execute())
        .unwrap()
        .iter()
        .map(|row| row.get::<String>("name").unwrap())
        .collect()
}

fn insert(db: &Kiseri, id: i64, name: &str) {
    block_on(
        db.insert_into("wizard")
            .values([("id", id.into()), ("name", name.into())])
            .execute(),
    )
    .unwrap();
}

#[test]
#[ignore = "needs the sync server of `just test-turso-sync`"]
fn a_second_replica_bootstraps_from_a_push_and_pulls_later_changes() {
    let _ = NEEDS_SERVER;
    let directory = Directory::new();
    let remote = remote_database();
    let (first, first_db) = replica(&directory, "first.db", &remote);
    block_on(sql::raw("create table wizard (id integer primary key, name text)").execute(&first_db)).unwrap();
    insert(&first_db, 1, "Harry Potter");
    block_on(first.sync().unwrap().push()).unwrap();

    let (second, second_db) = replica(&directory, "second.db", &remote);
    assert_eq!(names(&second_db), ["Harry Potter"], "the new replica starts from the remote");

    insert(&first_db, 2, "Hermione Granger");
    block_on(first.sync().unwrap().push()).unwrap();
    let pulled = block_on(second.sync().unwrap().pull()).unwrap();
    assert!(pulled, "the pull applied a change");
    assert_eq!(names(&second_db), ["Harry Potter", "Hermione Granger"]);
    assert!(!block_on(second.sync().unwrap().pull()).unwrap(), "nothing is left to pull");
}

#[test]
#[ignore = "needs the sync server of `just test-turso-sync`"]
fn the_last_push_wins() {
    let directory = Directory::new();
    let remote = remote_database();
    let (first, first_db) = replica(&directory, "first.db", &remote);
    block_on(sql::raw("create table wizard (id integer primary key, name text)").execute(&first_db)).unwrap();
    insert(&first_db, 1, "Draco");
    block_on(first.sync().unwrap().push()).unwrap();
    let (second, second_db) = replica(&directory, "second.db", &remote);

    block_on(sql::raw("update wizard set name = 'from the first replica'").execute(&first_db)).unwrap();
    block_on(sql::raw("update wizard set name = 'from the second replica'").execute(&second_db)).unwrap();
    block_on(first.sync().unwrap().push()).unwrap();
    block_on(second.sync().unwrap().push()).unwrap();
    block_on(first.sync().unwrap().pull()).unwrap();
    block_on(second.sync().unwrap().pull()).unwrap();

    assert_eq!(names(&first_db), ["from the second replica"]);
    assert_eq!(names(&second_db), ["from the second replica"]);
}

#[test]
#[ignore = "needs the sync server of `just test-turso-sync`"]
fn stats_count_the_traffic_and_a_checkpoint_runs() {
    let directory = Directory::new();
    let remote = remote_database();
    let (driver, db) = replica(&directory, "first.db", &remote);
    let sync = driver.sync().unwrap();
    block_on(sql::raw("create table wizard (id integer primary key, name text)").execute(&db)).unwrap();
    insert(&db, 1, "Luna Lovegood");
    assert_eq!(block_on(sync.stats()).unwrap().last_push_unix_time, None);

    block_on(sync.push()).unwrap();
    let stats = block_on(sync.stats()).unwrap();
    assert!(stats.last_push_unix_time.is_some());
    assert!(stats.network_sent_bytes > 0);

    block_on(sync.checkpoint()).unwrap();
    assert_eq!(names(&db), ["Luna Lovegood"]);
}

#[test]
#[ignore = "needs the sync server of `just test-turso-sync`"]
fn a_pull_waits_for_an_open_write_to_finish() {
    let directory = Directory::new();
    let remote = remote_database();
    let (first, first_db) = replica(&directory, "first.db", &remote);
    block_on(sql::raw("create table wizard (id integer primary key, name text)").execute(&first_db)).unwrap();
    block_on(first.sync().unwrap().push()).unwrap();
    let (second, second_db) = replica(&directory, "second.db", &remote);
    insert(&first_db, 1, "Cedric Diggory");
    block_on(first.sync().unwrap().push()).unwrap();

    // The second replica holds a write open while the pull starts; the engine retries until it ends.
    let trx = block_on(second_db.start_transaction().execute()).unwrap();
    block_on(
        trx.insert_into("wizard")
            .values([("id", 9.into()), ("name", "Cho Chang".into())])
            .execute(),
    )
    .unwrap();
    let closer = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        block_on(trx.rollback()).unwrap();
    });
    let pulled = block_on(second.sync().unwrap().pull());
    closer.join().unwrap();
    assert!(matches!(pulled, Ok(true)), "{pulled:?}");
}

#[test]
#[ignore = "needs the sync server of `just test-turso-sync`"]
fn a_pull_that_waits_too_long_fails_and_the_next_one_works_once_the_write_ends() {
    let directory = Directory::new();
    let remote = remote_database();
    let (first, first_db) = replica(&directory, "first.db", &remote);
    block_on(sql::raw("create table wizard (id integer primary key, name text)").execute(&first_db)).unwrap();
    block_on(first.sync().unwrap().push()).unwrap();
    let (second, second_db) = replica_pulling_for(&directory, "second.db", &remote, Duration::from_millis(300));
    insert(&first_db, 1, "Cedric Diggory");
    block_on(first.sync().unwrap().push()).unwrap();

    let trx = block_on(second_db.start_transaction().execute()).unwrap();
    block_on(
        trx.insert_into("wizard")
            .values([("id", 9.into()), ("name", "Cho Chang".into())])
            .execute(),
    )
    .unwrap();
    let sync = second.sync().unwrap();
    let started = Instant::now();
    let error = block_on(sync.pull()).unwrap_err();
    assert!(matches!(error, Error::Driver(_)), "{error:?}");
    assert!(error.to_string().contains("did not finish within 300ms"), "{error}");
    assert!(started.elapsed() < Duration::from_secs(5), "the wait is bounded");

    // The pull still runs, so another call is turned down at once instead of queuing behind it.
    let busy = block_on(sync.stats()).unwrap_err();
    assert!(busy.to_string().contains("still running"), "{busy}");
    let busy = block_on(sync.pull()).unwrap_err();
    assert!(busy.to_string().contains("still running"), "{busy}");

    block_on(trx.rollback()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let pulled = loop {
        match block_on(sync.pull()) {
            Ok(pulled) => break pulled,
            Err(error) => {
                assert!(Instant::now() < deadline, "the stuck pull never ended: {error}");
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    };
    // The pull that timed out applied the change, so this one finds nothing new.
    assert!(!pulled);
    assert_eq!(names(&second_db), ["Cedric Diggory"]);
}

#[test]
#[ignore = "needs the sync server of `just test-turso-sync`"]
fn a_pull_timeout_too_large_to_add_to_the_clock_means_no_bound() {
    let directory = Directory::new();
    let remote = remote_database();
    let (first, first_db) = replica(&directory, "first.db", &remote);
    block_on(sql::raw("create table wizard (id integer primary key, name text)").execute(&first_db)).unwrap();
    block_on(first.sync().unwrap().push()).unwrap();
    for (name, timeout) in [("max.db", Duration::MAX), ("huge.db", Duration::from_secs(1 << 40))] {
        let (second, _) = replica_pulling_for(&directory, name, &remote, timeout);
        block_on(second.sync().unwrap().pull()).unwrap();
    }
}

#[test]
fn an_unreachable_server_fails_at_build_without_echoing_the_token() {
    let directory = Directory::new();
    let token = "a-token-nobody-should-see";
    let error = block_on(
        TursoDriver::builder(directory.file("never.db"))
            .sync("http://127.0.0.1:1/db/hogwarts", token)
            .build(),
    )
    .unwrap_err();
    assert!(matches!(error, Error::Driver(_)), "{error:?}");
    assert!(!format!("{error:?} {error}").contains(token));
}

#[test]
fn the_builders_debug_output_leaves_the_token_and_the_url_out() {
    let builder = TursoDriver::builder("hogwarts.db").sync("https://secret-host.example/db/x", "secret-token");
    let text = format!("{builder:?}");
    assert!(!text.contains("secret"), "{text}");
}

#[test]
fn a_synced_file_cannot_also_be_encrypted_or_mvcc() {
    let directory = Directory::new();
    let key = "a".repeat(64);
    for builder in [
        TursoDriver::builder(directory.file("a.db"))
            .encryption("aegis256", key.as_str())
            .sync("http://127.0.0.1:1", "t"),
        TursoDriver::builder(directory.file("b.db"))
            .mvcc(true)
            .sync("http://127.0.0.1:1", "t"),
    ] {
        let error = block_on(builder.build()).unwrap_err();
        assert!(error.to_string().contains("cannot also be encrypted or use MVCC"), "{error}");
    }
}

#[test]
fn a_driver_without_sync_has_no_handle() {
    let driver = block_on(TursoDriver::in_memory()).unwrap();
    assert!(driver.sync().is_none());
}
