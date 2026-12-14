---
status: considering
created: 2026-12-15T02:29:58+07:00
updated: 2026-12-15T02:29:58+07:00
summary: "The Postgres driver cannot tell that an idle pooled connection died silently: SmolRuntime sets no TCP keepalive, tcp_user_timeout and keepalives_idle are applied on neither runtime, and recycle only checks is_closed, so the first query on a dead link hangs. One item, considering, with a trigger."
count: 1
---

# Postgres connection liveness

Found by plan-00008 phase 3, while the builder took over the settings that `tokio-postgres` applied itself. The two parts below share a symptom (a link that died without a reset is handed out and the first query on it hangs) and a fix.

## A pooled connection that died silently is handed out

- status: considering (trigger: a report of a query that hangs after a network or firewall change, or a plan that adds liveness settings to the builder)
  area: kiseri-postgres/runtime, kiseri-postgres/pool
  summary: Two gaps with one effect. (a) `TokioRuntime` turns keepalive on at the operating system's defaults (`src/runtime/tokio_runtime.rs:58`), `SmolRuntime` sets none (`src/runtime/smol_runtime.rs:127` sets `nodelay` only; the standard library cannot set keepalive without `socket2`, which is not approved), and the connection-string settings `tcp_user_timeout` and `keepalives_idle` (and `keepalives_interval`, `keepalives_retries`) are applied on neither runtime: `tokio-postgres` applied them only to sockets it opened itself, and the driver opens them through `Runtime::connect_tcp`. (b) `recycle` checks `is_closed` and sends no query (`src/pool.rs:488`), so a connection whose link died while it sat idle (a NAT or firewall that dropped the mapping, a server host that vanished, no reset delivered) is not closed until the operating system gives up, and the first query on it waits for that. This is how the pool behaved before plan-00008 (`deadpool-postgres` with `RecyclingMethod::Fast`), so nothing regressed; the plan accepted the SmolRuntime gap (owner, 2026-12-15).
  options:
    1. Leave as is and document it: a user behind a dropping network sets the system's keepalive, or puts a connection-string `connect_timeout` and a query timeout of their own around the driver.
    2. Approve `socket2` and set keepalive, `tcp_user_timeout`, and the idle, interval, and retry counts from the settings, on both runtimes.
    3. Add a check to `recycle` for a connection idle longer than a threshold (a `;` or `select 1` with a timeout through `Runtime::sleep`), which also covers a non-TCP link and needs no new dependency; a builder setting would name the threshold.
  plan: none yet
  trigger: a report of a query that hangs on an idle connection, or a plan that adds liveness settings to `PostgresDriverBuilder`; act on options 2 and 3 together, since a keepalive does not help a Unix socket and a health check does not replace the operating system's timeout.
