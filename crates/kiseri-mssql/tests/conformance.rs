//! The shared behavior suite on SQL Server: one database per case, dropped when the case ends.
//!
//! Ignored by default; `just test-mssql` runs it with `--include-ignored` against `MSSQL_URL`. The
//! user of the URL must be allowed to create and drop databases (`.env.example`, `compose.yaml`).

#![cfg(feature = "driver")]

mod common;

use std::future::Future;

use kiseri_conformance::{Fixture, Harness, Profile};

struct Mssql;

impl Harness for Mssql {
    fn profile() -> Profile {
        Profile {
            reports_insert_id: false,
            native_value_types: true,
            unique_violation_code: Some("2627"),
            primary_key_violation_code: Some("2627"),
            missing_table_code: Some("208"),
            single_connection: false,
            transaction_settings: false,
            savepoints: true,
            isolation_levels: true,
            foreign_key_actions: true,
            aborts_after_error: false,
            temp_tables: false,
            ignore_query_finishes: true,
            migration_lock: true,
            endless_number: "(select count_big(*) from sys.all_objects a cross join sys.all_objects b cross join sys.all_columns c where abs(checksum(a.object_id, b.object_id, c.column_id)) % 2 = 0)",
            slow_number: "(1000000 + (select count_big(*) from sys.all_objects a cross join sys.all_objects b where abs(checksum(a.object_id, b.object_id)) % 2 = 0))",
            returning_insert: true,
            returning_update: true,
            returning_delete: true,
            on_conflict: false,
            update_from: true,
            with_before_insert: true,
            materialized_ctes: false,
            aggregate_filter: false,
            index_if_exists: false,
            drop_index_on_table: true,
            view_columns_keep_shape: false,
            partial_indexes: true,
            inline_references: true,
            transactional_ddl: true,
            first_insert_id: false,
            text_type: "varchar(255)",
            cast_integer: "bigint",
            cast_float: "double precision",
            uuid_as_text: false,
            not_null_names_table: true,
            unique_names_table: true,
            functional_indexes: false,
            json_as_text: true,
            multi_table_writes: false,
            explain_format: None,
            explain_options: "",
            rejects_second_statement: false,
            create_table_as: false,
            alter_table_renames: false,
            explain: false,
            duplicate_key_upserts: false,
            view_columns_keep_nullability: true,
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
        common::seeded(Self::profile()).await
    }
}

kiseri_conformance::conformance_tests!(Mssql, #[ignore = "needs MSSQL_URL"]);
