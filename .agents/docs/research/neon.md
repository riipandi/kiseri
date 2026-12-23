# Neon: which driver, and what its pooled endpoint breaks (DR-1)

Researched 2026-12-23 for roadmap-00002 DR-1. Sources: Neon's docs, PgBouncer's docs, crates.io, the `tokio-postgres` 0.7.19 source, and the tree at `9701623` (v0.7.0). Probes ran against `postgres:18-trixie` behind PgBouncer 1.26.2 (`edoburu/pgbouncer`) with the settings Neon publishes. No probe ran against Neon itself: that needs an account. The scratch probes were not kept; their results are below.

## Answer

Neon needs no new crate and no new dialect. The direct endpoint is Postgres over TLS, which `kiseri-postgres` with `tls` is built for. The pooled endpoint (`-pooler` in the host name, the one Neon tells applications to use) is PgBouncer in transaction mode, and there `kiseri-postgres` has three defects. The first is a bug for every user of a transaction pooler, not only Neon's:

1. Dropping a query can cancel or kill another client's query.
2. The migration lock does not exclude a second migrator, and it leaks, so later runs hang.
3. After a schema change, a `select *` that ran before keeps failing with `0A000`.

## Neon's endpoints

| Fact | Source |
| --- | --- |
| The Rust guide (updated 2026-12-09) uses `sqlx` over the Postgres protocol. It names no Neon crate. | <https://neon.com/docs/guides/rust> |
| TLS is mandatory. The proxy routes by SNI; a client without it passes `options=endpoint%3D<id>`. | <https://neon.com/docs/connect/connection-errors> |
| Connection strings carry `sslmode=require&channel_binding=require`. Neon recommends `verify-full`; its certificates come from a public CA. | the Rust guide, <https://neon.com/docs/connect/connect-securely> |
| The pooler runs `pool_mode=transaction`, `max_client_conn=10000`, `default_pool_size` at 90% of `max_connections`, `max_prepared_statements=1000`, `query_wait_timeout=120`. | <https://neon.com/docs/connect/connection-pooling> |
| Not supported on the pooler: `SET`/`RESET`, `LISTEN`/`NOTIFY`, `WITH HOLD` cursors, SQL-level `PREPARE`, some temporary tables, `LOAD`, session advisory locks. Protocol-level prepared statements work. | same |
| Startup parameters the pooler takes: `client_encoding`, `DateStyle`, `TimeZone`, `standard_conforming_strings`, `application_name`, `IntervalStyle`, `default_transaction_read_only`. Others fail with `unsupported startup parameter`. | connection-errors |
| Migrations belong on the direct endpoint. Neon's Kysely guide says so because Kysely's `Migrator` takes a session advisory lock, as Kiseri's does. | <https://neon.com/docs/guides/kysely> |
| A compute suspends after 5 idle minutes and closes its connections ("terminating connection due to administrator command"). | connection-errors |

## Candidate clients

crates.io, 2026-12-23.

| Crate | Version, date | Downloads | Verdict |
| --- | --- | --- | --- |
| `tokio-postgres` (in the tree) | 0.7.19, 2026-12-03 | 106.7M | Keep |
| `neon-http` | 0.1.1, 2026-04-21 | 177 | Rejected: a backend for another HTTP core, almost no use |
| `neon-wasi-http` | 0.6.1, 2026-01-27 | 4,415 | Rejected: WASI programs only |
| `httpgres-client` | 0.7.0, 2026-12-14 | 20 | Rejected: new, for its own gateway |

No official Rust driver for Neon's HTTP or WebSocket endpoint turned up. HTTP has no interactive transactions, so Kiseri's `transaction()`, its streams, and its migrator could not run on it. Kysely core has no Neon dialect; Neon's guide pairs `PostgresDialect` with node-postgres and mentions the separate `kysely-neon` for edge runtimes, which rejects transactions and cannot run the migrator.

## Probes behind PgBouncer

### A dropped query hits another client

The driver reads `pg_backend_pid()` once per connection and keeps it (`crates/kiseri-postgres/src/driver.rs`, `before_query`), then cancels with `pg_cancel_backend(pid)` or `pg_terminate_backend(pid)` from a second connection (`signal_backend`). Behind a transaction pooler that process may be serving someone else by then.

Client A runs a query, client B's query takes that server connection, A runs a second query elsewhere and drops it. Eight rounds each:

| Target | `CancelQuery`: B failed | `KillSession`: B failed |
| --- | --- | --- |
| Postgres directly | 0 of 8 | 0 of 8 |
| PgBouncer | 8 of 8 (`Error::Cancelled`) | 7 of 8 (`57P01`) |
| PgBouncer, A with a pool of one | 0 of 8 | 0 of 8 |

A pool of one has no control connection, so the driver falls back to the protocol's cancel request (`Manager::cancel`) and closes its connection. PgBouncer routes that request by client. This is the fix: the path exists and only has to be chosen. After 300 ms the dropped query was still listed as active in 2 of 16 rounds on PgBouncer and 3 of 16 directly, so that is timing and not the pooler. Neon's own handling of a cancel request is not documented where I looked, and is unverified.

With a pool of 2 server connections in PgBouncer, B failed in 0 of 16: both were busy, so the probe's sequence did not arise there. It does not show that a small pool is safe.

`before_query` also costs a round trip per connection that means nothing behind a pooler.

### Migrations

- Two clients both got `pg_try_advisory_lock(42)` as true, on the same server process.
- The lock was still held after both clients had left.
- The migration cases of the conformance suite ran for more than 60 s and were stopped; the migrator waits up to an hour for the lock (`dialect/postgres_adapter.rs`, `LOCK_TIMEOUT`).

A transaction-level lock (`pg_try_advisory_xact_lock` in a transaction held open on a second connection) would pin a server connection, but Neon ends a transaction that sits idle for 5 minutes by default, so a long migration would lose its lock unnoticed.

### Prepared statements and schema changes

Protocol-level statements work. After `alter table .. add column` from another session, `select *` failed 20 times in 20, with `statement_cache_size` at 100 and at 0. PgBouncer maps equal SQL text to one server-side statement, so:

| Attempt | Result |
| --- | --- |
| The cached statement | `0A000` |
| Preparing the same text again (the driver's recovery, `run` in `driver.rs`) | `0A000`, already at prepare |
| Preparing the same text from a new client | `0A000`, already at prepare |
| Different SQL text | works |
| `query_typed` (an unnamed statement) | works, but it needs the parameter types, which a new client cannot learn: its prepare fails |

PgBouncer's remedy is `RECONNECT` on its admin console, which Neon does not expose as far as its docs say. Without the pooler: 0 failures in 20. The docs' advice to set `statement_cache_size(0)` for PgBouncer (`builder.rs:108`, the Postgres page of the docsite) does not help here and dates from before PgBouncer 1.21 tracked statements.

### The suite

- `tests/postgres.rs`: 25 of 26 pass. The failure expects a `connection()` block to hold one server connection.
- Conformance on tokio without the migration cases: 88 of 93 pass. The failures: a temporary table in a `connection()` block, and four cases about dropped queries and streams. `ignore_query_lets_the_statement_finish` is one of the four; stray cancels from the cases beside it are the likely cause, not confirmed.
- `tests/cancellation.rs`: 4 of 8 pass, all 8 directly. `a_cancel_never_reaches_the_next_query_on_a_reused_connection` fails in round 2.

Transactions, savepoints, streams, and the commit check (`select 1; commit`) passed.

### Connection parameters

- `options=-c statement_timeout=5000` is refused. `options=-c search_path=..` passed on Postgres 18 with stock PgBouncer; Neon's list leaves it out, so expect a refusal there.
- `tokio-postgres` reads `channel_binding`. `require` without TLS fails to authenticate, as it should. Over TLS it depends on the connector and is unverified.
- `tokio-postgres` does not know `sslmode=verify-full`. The CLI maps it (`crates/kiseri-cli/src/tls.rs`); a library user writes `require` and lets the connector check the certificate.

## Unverified until a run against Neon

SNI and channel binding with `tokio-postgres-rustls`, the cancel request through Neon's proxy (direct and pooled), what a pooled connection sees when the compute suspends, and whether waking fits the 5 s connect timeout.
