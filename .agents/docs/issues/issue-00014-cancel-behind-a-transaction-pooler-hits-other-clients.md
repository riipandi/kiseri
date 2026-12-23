---
status: open
created: 2026-12-23T12:41:09+07:00
updated: 2026-12-23T13:06:04+07:00
summary: "Behind PgBouncer in transaction mode, a dropped Postgres query can cancel or kill another client's query, the migration lock leaks, and select * keeps failing after a schema change. Three items, planned in plan-00021."
count: 3
---

# The Postgres driver is unsafe behind a transaction pooler

Found while researching Neon (`research/neon.md`, "Probes behind PgBouncer"). It affects v0.1.0 to v0.7.0 with any pooler in transaction mode. A direct connection is not affected.

## A dropped query cancels another client's query

- status: resolved (2026-12-23; plan-00021 phase 2: `PostgresDriverBuilder::transaction_pooler`, checked by `tests/transaction_pooler.rs`; a caller behind a pooler other than Neon's has to turn it on)
  area: kiseri-postgres (`src/driver.rs`, `before_query`, `signal_backend`)
  summary: the driver keeps the `pg_backend_pid()` it read once and signals that process later, when it may serve another client. The other client's query failed in 8 of 8 rounds with `CancelQuery` and 7 of 8 with `KillSession`; 0 of 16 directly.
  plan: plan-00021 phase 2
  workaround: `max_size(1)`, which makes the driver send a protocol cancel request, or `CancelStrategy::IgnoreQuery` on the dialect.

## The migration lock leaks and does not exclude

- status: resolved (2026-12-23; plan-00021 phase 3: with `transaction_pooler` on, the migrator refuses with `MigrationError::NoSession` before it connects)
  area: kiseri-postgres (`src/dialect/postgres_adapter.rs`), kiseri (`src/migration/migrator.rs`)
  summary: `pg_try_advisory_lock` belongs to the server session, which the pooler shares: two clients held it at once, and it stayed held after both had left. A later migrator then waits up to an hour.
  plan: plan-00021 phase 3
  workaround: run migrations on a direct connection.

## A statement stays stale after a schema change

- status: open
  area: kiseri-postgres (`src/driver.rs`, `run`)
  summary: the recovery from `0A000` prepares the same SQL text again, which PgBouncer maps to the same stale server statement, so `select *` failed 20 times in 20, with the statement cache on and off.
  plan: plan-00021 phase 4
  workaround: name the columns instead of `select *`.
