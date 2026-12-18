//! The shared behavior suite on a Turso database file.

mod common;

use std::future::Future;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use kiseri::Kiseri;
use kiseri_conformance::{Fixture, Harness, Profile, seed};
use kiseri_sqlite::SqliteDialect;
use kiseri_turso::TursoDriver;

/// Removes the directory that holds the case's database file, after the connections are gone.
struct Directory(PathBuf);

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct TursoFile;

impl Harness for TursoFile {
    fn profile() -> Profile {
        Profile {
            reports_insert_id: true,
            native_value_types: false,
            unique_violation_code: None,
            primary_key_violation_code: None,
            missing_table_code: None,
            single_connection: true,
            transaction_settings: false,
            aborts_after_error: false,
            temp_tables: true,
            ignore_query_finishes: true,
            migration_lock: true,
            endless_number: "(with recursive c(x) as (select 1 union all select x + 1 from c) select count(*) from c)",
            slow_number: "(with recursive c(x) as (select 1 union all select x + 1 from c where x < 1500000) select count(*) from c)",
        }
    }

    fn block_on<T>(future: impl Future<Output = T>) -> T {
        common::block_on(future)
    }

    async fn seeded() -> Fixture {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let directory = std::env::temp_dir().join(format!(
            "kiseri-turso-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let driver = TursoDriver::open(directory.join("hogwarts.db"))
            .await
            .unwrap()
            .acquire_timeout(Duration::from_millis(300));
        common::run(&driver, seed::SQLITE).await.unwrap();
        let db = Kiseri::new(SqliteDialect::new(driver.clone()));
        Fixture::new(db, driver, Self::profile(), Directory(directory))
    }
}

kiseri_conformance::conformance_tests!(TursoFile);
