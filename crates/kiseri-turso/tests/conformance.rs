//! The shared behavior suite on in-memory Turso.

mod common;

use std::future::Future;
use std::time::Duration;

use kiseri::Kiseri;
use kiseri_conformance::{Fixture, Harness, Profile, seed};
use kiseri_sqlite::SqliteDialect;
use kiseri_turso::TursoDriver;

struct TursoMemory;

impl Harness for TursoMemory {
    fn profile() -> Profile {
        Profile {
            reports_insert_id: true,
            native_value_types: false,
            // Turso sends no result code, so `code()` is `None`; `kind()` still comes from the message.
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
            // Turso walks this CTE about three times slower than SQLite, so the bound is lower than SQLite's.
            slow_number: "(with recursive c(x) as (select 1 union all select x + 1 from c where x < 1500000) select count(*) from c)",
        }
    }

    fn block_on<T>(future: impl Future<Output = T>) -> T {
        common::block_on(future)
    }

    async fn seeded() -> Fixture {
        // A short wait, so a case that finds the connection held fails soon.
        let driver = TursoDriver::in_memory()
            .await
            .unwrap()
            .acquire_timeout(Duration::from_millis(300));
        common::run(&driver, seed::SQLITE).await.unwrap();
        let db = Kiseri::new(SqliteDialect::new(driver.clone()));
        Fixture::new(db, driver, Self::profile(), ())
    }
}

kiseri_conformance::conformance_tests!(TursoMemory);
