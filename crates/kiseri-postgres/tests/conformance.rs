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
        let schema = common::Fixture::with_seed(8, Duration::from_millis(300), seed::POSTGRES).await;
        Fixture::new(schema.db.clone(), Self::profile(), schema)
    }
}

kiseri_conformance::conformance_tests!(Postgres, #[ignore = "needs DATABASE_URL"]);
