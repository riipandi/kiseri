//! The shared behavior suite on MySQL: one database per case, dropped when the case ends.
//!
//! Ignored by default; `just test-mysql` runs it with `--include-ignored` against `MYSQL_URL`. The
//! user of the URL must be allowed to create and drop databases (`.env.example`, `compose.yaml`).

#![cfg(feature = "driver")]

mod common;

use std::future::Future;

use kiseri::Kiseri;
use kiseri_conformance::{Fixture, Harness, Profile};
use kiseri_mysql::MysqlDialect;

struct Mysql;

impl Harness for Mysql {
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
            endless_number: "(select 1000000 + sleep(30))",
            slow_number: "(select 1000000 + sleep(0.4))",
            returning_insert: false,
            returning_update: false,
            returning_delete: false,
            on_conflict: false,
            update_from: false,
            with_before_insert: false,
            materialized_ctes: false,
            aggregate_filter: false,
            index_if_exists: false,
            drop_index_on_table: true,
            view_columns_keep_shape: true,
            partial_indexes: false,
            inline_references: false,
            transactional_ddl: false,
            first_insert_id: true,
            text_type: "varchar(100)",
            cast_integer: "signed",
            cast_float: "double",
            uuid_as_text: true,
            not_null_names_table: false,
            unique_names_table: true,
            functional_indexes: true,
            json_as_text: false,
            multi_table_writes: true,
            explain_format: Some(kiseri::ExplainFormat::Json),
            explain_options: "analyze",
            rejects_second_statement: true,
            create_table_as: true,
            alter_table_renames: true,
            explain: true,
            duplicate_key_upserts: true,
            view_columns_keep_nullability: false,
            drop_index_if_exists: false,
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
        common::seeded("MYSQL_URL", Self::profile(), |driver| Kiseri::new(MysqlDialect::new(driver))).await
    }
}

kiseri_conformance::conformance_tests!(Mysql, #[ignore = "needs MYSQL_URL"]);
