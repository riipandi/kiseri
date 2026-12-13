---
status: open
created: 2026-12-13T21:21:47+07:00
updated: 2026-12-13T21:21:47+07:00
summary: "A second migrator that waits for the Postgres advisory lock deadlocks the first one when it runs create index concurrently; the plan and Kysely both take the lock with one blocking statement."
count: 1
---

# Findings of the migrator build

Found while building the Migrator (plan-00003, phase 5). Reproduced against Postgres 18 with a scratch test, since deleted.

## A waiting migrator deadlocks `create index concurrently`

- status: open
  area: kiseri/dialect/postgres (`PostgresAdapter::acquire_migration_lock`)
  summary: the lock is one blocking statement, `with set_timeout as (...) select pg_advisory_lock(key) ...` (`crates/kiseri/src/dialect/postgres/postgres_adapter.rs`), as Kysely's `postgres-adapter.ts:18-39`. While it waits, its transaction holds a snapshot. A migration run by the first migrator with `-- +kiseri NO TRANSACTION` and `create index concurrently` waits for every transaction with an older snapshot, so the first migrator waits for the second (snapshot) and the second waits for the first (advisory lock). Postgres reports `40P01 deadlock detected` after `deadlock_timeout` (1 s) to one of them: in the reproduction the migrator that held the lock failed on the index, left an invalid index behind, and the second then failed with `42P07 relation already exists`. Reproduced: migrator A runs a no-transaction migration that sleeps two seconds, then `create index concurrently`; migrator B starts half a second in. The Postgres test file takes turns for this reason (`crates/kiseri-postgres/tests/migration.rs`, `TURN`). Two migrators racing is the case the lock exists for, and `create index concurrently` is the case `NO TRANSACTION` exists for, so the pair is likely in a rolling deploy.
  plan: none yet. Option 1: keep the blocking statement and document the trap (matches Kysely and the plan). Option 2 (recommended): wait with `pg_try_advisory_lock` in a loop, sleeping on the server with `select pg_sleep(0.1)` between attempts and giving up after the one-hour timeout measured with `std::time::Instant`; a sleeping statement holds a snapshot for 100 ms at most and waits on no lock, so the cycle cannot form, and core needs no timer. Cost: up to 100 ms of latency to take a released lock, and a polling loop instead of the server's queue (no fairness).
  trigger: the owner picks an option; Option 2 changes P6 of plan-00003.
