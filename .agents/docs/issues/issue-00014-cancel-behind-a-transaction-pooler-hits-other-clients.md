---
status: open
created: 2026-12-23T12:41:09+07:00
updated: 2026-12-23T13:32:24+07:00
summary: "Behind PgBouncer in transaction mode, a dropped Postgres query can cancel or kill another client's query, the migration lock leaks, and select * keeps failing after a schema change. Three items, planned in plan-00021 and resolved, and a fourth found in its phase 4: rows read under the wrong column name. A fifth, found in its phase 5: the CLI migrates through a pooler it cannot recognize."
count: 5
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

- status: resolved (2026-12-23; plan-00021 phase 4: with `transaction_pooler` on, the query is prepared under a new text, checked by `tests/transaction_pooler.rs`)
  area: kiseri-postgres (`src/driver.rs`, `run`)
  summary: the recovery from `0A000` prepares the same SQL text again, which PgBouncer maps to the same stale server statement, so `select *` failed 20 times in 20, with the statement cache on and off.
  plan: plan-00021 phase 4
  workaround: name the columns instead of `select *`.

## A replaced column is read under the old name

- status: open
  area: kiseri-postgres (`src/driver.rs`, `run`, `open`, `open_rows`)
  summary: the driver decodes rows by the columns it got when it prepared the statement. Behind PgBouncer the statement may run on a server connection that has not seen it, which plans it for the present schema and reports nothing. Probe on PgBouncer 1.26.2: after `drop b, add c int default 7` from another session, `select *` returned 7 as column `b`. Another number of columns is noticed (an error, once). Every client that keeps named statements behind such a pooler has this.
  plan: none; needs the owner's pick. Learn the parameter types from the prepared statement, then run with `query_typed`, which parses, binds, describes, and runs in one round trip, so the columns always fit and `0A000` cannot occur; the server then plans every run. N4 rejected an unnamed statement because a new client does not know the parameter types, which the first step answers.
  workaround: name the columns instead of `select *`, which makes the server refuse a dropped one.

## The CLI migrates through a pooler it does not recognize

- status: open
  area: kiseri-cli (`src/migration/mod.rs`, `refuse_a_pooler`; `src/context.rs`, `open_postgres`)
  summary: the CLI turns the pooler setting on only for Neon's pooled hosts, and has no way to be told about another pooler. Probe on PgBouncer 1.26.2: `migration:run` through port 6432 succeeded, so the lock it took does not exclude a second migrator (second item above). No lock was left behind in that one run.
  plan: none; needs the owner's pick of a name, a key in `kiseri.toml` or a flag, that calls `transaction_pooler(true)`.
  workaround: run migrations on a direct connection.
