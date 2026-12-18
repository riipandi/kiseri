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
            aborts_after_error: false,
            // The client refuses `create temp table`: a connection holds no state of its own.
            temp_tables: false,
            // The server stops a statement when its client goes away.
            ignore_query_finishes: false,
            migration_lock: false,
            endless_number: "(with recursive c(x) as (select 1 union all select x + 1 from c) select count(*) from c)",
            slow_number: "(with recursive c(x) as (select 1 union all select x + 1 from c where x < 4000000) select count(*) from c)",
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
