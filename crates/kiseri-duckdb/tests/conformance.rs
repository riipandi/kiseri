//! The shared behavior suite on in-memory DuckDB.

#![cfg(feature = "driver")]

mod common;

use std::future::Future;
use std::time::Duration;

use kiseri::{ExplainFormat, Kiseri};
use kiseri_conformance::{Fixture, Harness, Profile, seed};
use kiseri_duckdb::{DuckdbDialect, DuckdbDriver};

struct Duckdb;

impl Harness for Duckdb {
    fn profile() -> Profile {
        Profile {
            // `returning` is how DuckDB reports a new key; the driver has no insert id.
            reports_insert_id: false,
            native_value_types: true,
            // DuckDB sends no result code, so `code()` is `None`; `kind()` still comes from the message.
            unique_violation_code: None,
            primary_key_violation_code: None,
            missing_table_code: None,
            single_connection: true,
            transaction_settings: true,
            savepoints: false,
            isolation_levels: false,
            foreign_key_actions: false,
            aborts_after_error: true,
            temp_tables: true,
            ignore_query_finishes: true,
            migration_lock: true,
            endless_number: "(select count(*) from range(100000000000) t(r) where hash(r) % 2 = 0)",
            slow_number: "(1000000 + (select count(*) from range(300000000) t(r) where hash(r) % 2 = 0))",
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
            partial_indexes: false,
            inline_references: true,
            transactional_ddl: true,
            first_insert_id: false,
            text_type: "text",
            cast_integer: "bigint",
            cast_float: "double",
            uuid_as_text: true,
            not_null_names_table: true,
            unique_names_table: false,
            functional_indexes: true,
            json_as_text: true,
            multi_table_writes: false,
            explain_format: Some(ExplainFormat::Json),
            explain_options: "analyze",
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
        // A short wait, so a case that finds the connection held fails soon.
        let driver = DuckdbDriver::open_in_memory()
            .unwrap()
            .acquire_timeout(Duration::from_millis(300));
        common::run(&driver, seed::DUCKDB).await.unwrap();
        let db = Kiseri::new(DuckdbDialect::new(driver.clone()));
        // DuckDB reports every table in its schema, `main` unless a case makes another.
        Fixture::new(db, driver, Self::profile(), ()).in_schema("main")
    }
}

kiseri_conformance::conformance_tests!(Duckdb);
