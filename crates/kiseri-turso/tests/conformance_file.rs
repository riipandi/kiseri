//! The shared behavior suite on a Turso database file.

mod common;

use std::future::Future;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use kiseri::Kiseri;
use kiseri_conformance::{Fixture, Harness, Profile, seed};
use kiseri_turso::{SqliteDialect, TursoDriver};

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
            savepoints: true,
            isolation_levels: true,
            foreign_key_actions: true,
            aborts_after_error: false,
            temp_tables: true,
            ignore_query_finishes: true,
            migration_lock: true,
            endless_number: "(with recursive c(x) as (select 1 union all select x + 1 from c) select count(*) from c)",
            slow_number: "(with recursive c(x) as (select 1 union all select x + 1 from c where x < 1500000) select count(*) from c)",
            returning_insert: true,
            returning_update: true,
            returning_delete: true,
            on_conflict: true,
            update_from: true,
            with_before_insert: true,
            materialized_ctes: true,
            aggregate_filter: true,
            index_if_exists: true,
            drop_index_on_table: false,
            view_columns_keep_shape: false,
            partial_indexes: true,
            inline_references: true,
            transactional_ddl: true,
            first_insert_id: false,
            text_type: "text",
            cast_integer: "bigint",
            cast_float: "double precision",
            uuid_as_text: false,
            not_null_names_table: true,
            unique_names_table: true,
            functional_indexes: true,
            json_as_text: false,
            multi_table_writes: false,
            explain_format: None,
            explain_options: "query plan",
            rejects_second_statement: true,
            create_table_as: true,
            alter_table_renames: true,
            explain: true,
            duplicate_key_upserts: false,
            view_columns_keep_nullability: false,
            drop_index_if_exists: true,
            transactions: true,
            enforced_keys: true,
            change_counts: true,
            nullable_by_default: true,
            auto_increment: true,
            default_values: true,
            explain_writes: true,
            not_materialized_ctes: true,
            create_index: true,
            datetime_is_instant: false,
            sql_after_values: true,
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
