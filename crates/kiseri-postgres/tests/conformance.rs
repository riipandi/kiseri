//! The shared behavior suite on Postgres: one schema per case, dropped when the case ends.
//!
//! Ignored by default; `just test-pg` runs it with `--include-ignored`.

#![cfg(feature = "driver")]

mod common;

use std::future::Future;
use std::time::Duration;

use kiseri_conformance::{Fixture, Harness, Profile, seed};

struct Postgres;

impl Harness for Postgres {
    fn profile() -> Profile {
        Profile {
            reports_insert_id: false,
            native_value_types: true,
            unique_violation_code: "23505",
            primary_key_violation_code: "23505",
            missing_table_code: "42P01",
            single_connection: false,
            transaction_settings: true,
            aborts_after_error: true,
            stream_reports_counts: false,
            endless_number: "(select 1000000 + count(*) from pg_sleep(30))",
            slow_number: "(select 1000000 + count(*) from pg_sleep(1.2))",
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
        // Two connections, the most a case may rely on: a case that checks a connection is freed
        // repeats three times, so a leak runs the pool dry.
        let schema = common::Fixture::with_seed(2, Duration::from_secs(1), seed::POSTGRES).await;
        let name = schema.schema.clone();
        Fixture::new(schema.db.clone(), schema.driver.clone(), Self::profile(), schema).in_schema(name)
    }
}

kiseri_conformance::conformance_tests!(Postgres, #[ignore = "needs DATABASE_URL"]);
