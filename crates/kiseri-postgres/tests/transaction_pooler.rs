//! The driver behind a PgBouncer in transaction mode, where a server connection belongs to a client
//! only for one transaction. The driver connects to `PGBOUNCER_URL`; setup and checks go straight to
//! `DATABASE_URL`. The shared suite runs there too (`conformance.rs`, module `pgbouncer`).
//!
//! Ignored by default; `just test-pgbouncer` runs them with `--include-ignored`.

#![cfg(all(feature = "driver", feature = "runtime-tokio"))]

mod common;

// The module name is the filter the recipes use to run or skip these tests.
mod pgbouncer {
    use super::common::{pgbouncer_url, raw_client};

    /// Guards the setup: the other tests mean something only when clients share server connections.
    /// The pooler opens at most 50 (`default_pool_size` in `compose.yaml`), so 60 clients that stay
    /// connected are all answered only if it takes a server connection back after each statement.
    #[tokio::test]
    #[ignore = "needs PGBOUNCER_URL"]
    async fn more_clients_than_server_connections_are_answered() {
        let mut clients = Vec::new();
        for _ in 0..60 {
            let client = raw_client(&pgbouncer_url()).await;
            client.query_one("select 1", &[]).await.unwrap();
            clients.push(client);
        }
    }
}
