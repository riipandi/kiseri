//! The shared behavior suite on a remote libSQL database: one namespace of the server of `just
//! test-libsql` per case. Ignored by default; the recipe runs it with `--include-ignored`.

mod common;

use std::future::Future;

use kiseri_conformance::{Fixture, Harness, Profile};

struct Libsql;

impl Harness for Libsql {
    fn profile() -> Profile {
        Profile {
            // `execute` reports `last_insert_rowid`; a statement with columns reports none.
            reports_insert_id: true,
            native_value_types: false,
            // The server sends the primary result code only, so `code()` is `None`.
            unique_violation_code: None,
            primary_key_violation_code: None,
            missing_table_code: None,
            single_connection: false,
            transaction_settings: false,
            savepoints: true,
            isolation_levels: true,
            foreign_key_actions: true,
            aborts_after_error: false,
            // The client refuses `create temp table`: a connection holds no state of its own.
            temp_tables: false,
            // The server stops a statement when its client goes away.
            ignore_query_finishes: false,
            migration_lock: true,
            endless_number: "(with recursive c(x) as (select 1 union all select x + 1 from c) select count(*) from c)",
            slow_number: "(with recursive c(x) as (select 1 union all select x + 1 from c where x < 4000000) select count(*) from c)",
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
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(future)
    }

    async fn seeded() -> Fixture {
        let seeded = common::seeded().await;
        Fixture::new(seeded.db.clone(), seeded.driver.clone(), Self::profile(), seeded)
    }
}

kiseri_conformance::conformance_tests!(Libsql, #[ignore = "needs the libsql server of `just test-libsql`"]);
