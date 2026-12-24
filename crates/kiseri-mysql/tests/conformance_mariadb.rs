//! The shared behavior suite on MariaDB: one database per case, dropped when the case ends.
//!
//! Ignored by default; `just test-mariadb` runs it with `--include-ignored` against `MARIADB_URL`. The
//! user of the URL must be allowed to create and drop databases (`.env.example`, `compose.yaml`).

#![cfg(feature = "driver")]

mod common;

use std::future::Future;

use kiseri::Kiseri;
use kiseri_conformance::{Fixture, Harness, Profile};
use kiseri_mysql::MariadbDialect;

struct Mariadb;

impl Harness for Mariadb {
    fn profile() -> Profile {
        Profile {
            reports_insert_id: true,
            native_value_types: true,
            unique_violation_code: Some("1062"),
            primary_key_violation_code: Some("1062"),
            missing_table_code: Some("1146"),
            single_connection: false,
            transaction_settings: true,
            savepoints: true,
            isolation_levels: true,
            foreign_key_actions: true,
            aborts_after_error: false,
            temp_tables: true,
            ignore_query_finishes: true,
            migration_lock: true,
            // Not `sleep`: a statement that sleeps ends late and unevenly after `KILL QUERY` on MariaDB, so
            // the long query reads rows, which the server stops at once.
            endless_number: "(select 1000000 + count(*) from seq_1_to_1000000000 where seq % 7 = 3)",
            slow_number: "(select 1000000 + sleep(0.4))",
            returning_insert: true,
            returning_update: false,
            returning_delete: true,
            on_conflict: false,
            update_from: false,
            with_before_insert: false,
            materialized_ctes: false,
            aggregate_filter: false,
            index_if_exists: true,
            drop_index_on_table: true,
            view_columns_keep_shape: true,
            partial_indexes: false,
            inline_references: true,
            transactional_ddl: false,
            first_insert_id: true,
            text_type: "varchar(100)",
            cast_integer: "signed",
            cast_float: "double",
            uuid_as_text: true,
            not_null_names_table: false,
            unique_names_table: false,
            functional_indexes: false,
            json_as_text: true,
            multi_table_writes: true,
            explain_format: Some(kiseri::ExplainFormat::Json),
            explain_options: "extended",
            rejects_second_statement: true,
            create_table_as: true,
            alter_table_renames: true,
            explain: true,
            duplicate_key_upserts: true,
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
        common::seeded("MARIADB_URL", Self::profile(), |driver| {
            Kiseri::new(MariadbDialect::new(driver))
        })
        .await
    }
}

mod against_mariadb {
    use super::*;

    kiseri_conformance::conformance_tests!(Mariadb, #[ignore = "needs MARIADB_URL"]);
}
