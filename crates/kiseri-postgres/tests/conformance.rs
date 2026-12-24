//! The shared behavior suite on Postgres: one schema per case, dropped when the case ends.
//!
//! It runs once on tokio and once on smol, so both runtimes meet the same contract. Ignored by
//! default; `just test-pg` runs it with `--include-ignored`. The `pgbouncer` module runs it once more
//! through a pooler in transaction mode, with `just test-pgbouncer`.

#![cfg(all(feature = "driver", any(feature = "runtime-tokio", feature = "runtime-smol")))]

mod common;

use kiseri_conformance::{Fixture, Profile};

fn profile() -> Profile {
    Profile {
        reports_insert_id: false,
        native_value_types: true,
        unique_violation_code: Some("23505"),
        primary_key_violation_code: Some("23505"),
        missing_table_code: Some("42P01"),
        single_connection: false,
        transaction_settings: true,
        savepoints: true,
        isolation_levels: true,
        foreign_key_actions: true,
        aborts_after_error: true,
        temp_tables: true,
        ignore_query_finishes: true,
        migration_lock: true,
        endless_number: "(select 1000000 + count(*) from pg_sleep(30))",
        slow_number: "(select 1000000 + count(*) from pg_sleep(1.2))",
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
        explain_format: Some(kiseri::ExplainFormat::Json),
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

/// A fixture on `runtime`: two connections, the most a case may rely on (a case that checks a
/// connection is freed repeats three times, so a leak runs the pool dry), waiting one second.
async fn seeded(runtime: impl kiseri_postgres::Runtime) -> Fixture {
    let schema = common::Fixture::with_seed_on(
        runtime,
        2,
        std::time::Duration::from_secs(1),
        kiseri_conformance::seed::POSTGRES,
    )
    .await;
    let name = schema.schema.clone();
    Fixture::new(schema.db.clone(), schema.driver.clone(), profile(), schema).in_schema(name)
}

/// The suite on tokio, on a current-thread runtime per case.
#[cfg(feature = "runtime-tokio")]
mod tokio_runtime {
    use std::future::Future;

    use kiseri_conformance::{Fixture, Harness, Profile};

    struct Postgres;

    impl Harness for Postgres {
        fn profile() -> Profile {
            super::profile()
        }

        fn block_on<T>(future: impl Future<Output = T>) -> T {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(future)
        }

        async fn seeded() -> Fixture {
            super::seeded(kiseri_postgres::TokioRuntime::new()).await
        }
    }

    kiseri_conformance::conformance_tests!(Postgres, #[ignore = "needs DATABASE_URL"]);
}

/// The suite on smol: `SmolRuntime` for the driver and `async_io::block_on` for the case, with no
/// tokio runtime on the test thread.
#[cfg(feature = "runtime-smol")]
mod smol_runtime {
    use std::future::Future;

    use kiseri_conformance::{Fixture, Harness, Profile};

    struct Postgres;

    impl Harness for Postgres {
        fn profile() -> Profile {
            super::profile()
        }

        fn block_on<T>(future: impl Future<Output = T>) -> T {
            async_io::block_on(future)
        }

        async fn seeded() -> Fixture {
            super::seeded(kiseri_postgres::SmolRuntime::new()).await
        }
    }

    kiseri_conformance::conformance_tests!(Postgres, #[ignore = "needs DATABASE_URL"]);
}

/// The suite on tokio, through a PgBouncer in transaction mode. `just test-pgbouncer` leaves out
/// `conformance::migrations`: the migration lock belongs to a server session, which the pooler
/// gives to another client between transactions.
#[cfg(feature = "runtime-tokio")]
mod pgbouncer {
    use std::future::Future;
    use std::time::Duration;

    use kiseri_conformance::{Fixture, Harness, Profile, seed};

    use super::common;

    struct Pooled;

    impl Harness for Pooled {
        fn profile() -> Profile {
            Profile {
                // A temporary table stays on the server connection that made it, and the next
                // statement of the same client may run on another one.
                temp_tables: false,
                ..super::profile()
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
            let schema = common::Fixture::with_url(
                &common::pgbouncer_url(),
                kiseri_postgres::TokioRuntime::new(),
                2,
                Duration::from_secs(1),
                seed::POSTGRES,
                |builder| builder.transaction_pooler(true),
            )
            .await;
            let name = schema.schema.clone();
            Fixture::new(schema.db.clone(), schema.driver.clone(), Self::profile(), schema).in_schema(name)
        }
    }

    kiseri_conformance::conformance_tests!(Pooled, #[ignore = "needs PGBOUNCER_URL"]);
}
