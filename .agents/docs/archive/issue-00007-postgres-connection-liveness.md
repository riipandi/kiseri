---
status: resolved
created: 2026-12-15T02:29:58+07:00
updated: 2026-12-15T15:00:00+07:00
summary: "The Postgres driver could not tell that an idle pooled connection died silently: SmolRuntime set no TCP keepalive, tcp_user_timeout and keepalives_idle were applied on neither runtime, and recycle only checked is_closed, so the first query on a dead link hung. One item, resolved by plan-00011 (options 2 and 3 together)."
count: 1
---

# Postgres connection liveness

Found by plan-00008 phase 3, while the builder took over the settings that `tokio-postgres` applied itself. The two parts below share a symptom (a link that died without a reset is handed out and the first query on it hangs) and a fix.

## A pooled connection that died silently is handed out

- status: resolved (2026-12-15, plan-00011 phases 2 and 3)
  area: kiseri-postgres/runtime, kiseri-postgres/pool
  summary: Two gaps with one effect. (a) `TokioRuntime` turns keepalive on at the operating system's defaults (`src/runtime/tokio_runtime.rs:58`), `SmolRuntime` sets none (`src/runtime/smol_runtime.rs:127` sets `nodelay` only; the standard library cannot set keepalive without `socket2`, which is not approved), and the connection-string settings `tcp_user_timeout` and `keepalives_idle` (and `keepalives_interval`, `keepalives_retries`) are applied on neither runtime: `tokio-postgres` applied them only to sockets it opened itself, and the driver opens them through `Runtime::connect_tcp`. (b) `recycle` checks `is_closed` and sends no query (`src/pool.rs:488`), so a connection whose link died while it sat idle (a NAT or firewall that dropped the mapping, a server host that vanished, no reset delivered) is not closed until the operating system gives up, and the first query on it waits for that. This is how the pool behaved before plan-00008 (`deadpool-postgres` with `RecyclingMethod::Fast`), so nothing regressed; the plan accepted the SmolRuntime gap (owner, 2026-12-15).
  options:
    1. Leave as is and document it: a user behind a dropping network sets the system's keepalive, or puts a connection-string `connect_timeout` and a query timeout of their own around the driver.
    2. Approve `socket2` and set keepalive, `tcp_user_timeout`, and the idle, interval, and retry counts from the settings, on both runtimes.
    3. Add a check to `recycle` for a connection idle longer than a threshold (a `;` or `select 1` with a timeout through `Runtime::sleep`), which also covers a non-TCP link and needs no new dependency; a builder setting would name the threshold.
  plan: plan-00011 phases 2 and 3.
  resolution: the owner picked options 2 and 3 together (2026-12-15, plan-00011 Q2). `socket2` (approved) applies `keepalives`, `keepalives_idle`, `keepalives_interval`, `keepalives_retries`, and `tcp_user_timeout` from the connection string on both runtimes: `Runtime::connect_tcp` takes a `TcpOptions` and `apply_tcp_options` (`crates/kiseri-postgres/src/runtime/mod.rs`) sets them. `Manager::recycle` (`crates/kiseri-postgres/src/pool.rs`) sends an empty query to a connection idle for at least `PostgresDriverBuilder::health_check_after` (30 s by default), raced against the connect timeout, and a failure replaces the connection. Tests: `tcp_options_come_from_the_connection_string` and `the_options_reach_the_socket` (`runtime/mod.rs`), and `an_idle_dead_link_is_replaced_on_tokio` and `..._on_smol` with `no_health_check_hands_out_a_dead_link_on_...` (`driver/tests.rs`, a TCP proxy that stops forwarding). D68.
  trigger: None, closed.
