---
status: resolved
created: 2026-12-13T21:21:47+07:00
updated: 2026-12-13T22:12:00+07:00
summary: "A second migrator that waits for the Postgres advisory lock deadlocks the first one when it runs create index concurrently; the plan and Kysely both take the lock with one blocking statement."
count: 1
---

# Findings of the migrator build

Found while building the Migrator (plan-00003, phase 5). Reproduced against Postgres 18 with a scratch test, since deleted.

## A waiting migrator deadlocks `create index concurrently`

- status: resolved (2026-12-13, the commit `fix(core): wait for the Postgres migration lock without blocking`; the owner picked Option 2)
  area: kiseri/dialect/postgres (`PostgresAdapter::acquire_migration_lock`)
  summary: the lock is one blocking statement, `with set_timeout as (...) select pg_advisory_lock(key) ...` (`crates/kiseri/src/dialect/postgres/postgres_adapter.rs`), as Kysely's `postgres-adapter.ts:18-39`. While it waits, its transaction holds a snapshot. A migration run by the first migrator with `-- +kiseri NO TRANSACTION` and `create index concurrently` waits for every transaction with an older snapshot, so the first migrator waits for the second (snapshot) and the second waits for the first (advisory lock). Postgres reports `40P01 deadlock detected` after `deadlock_timeout` (1 s) to one of them: in the reproduction the migrator that held the lock failed on the index, left an invalid index behind, and the second then failed with `42P07 relation already exists`. Reproduced: migrator A runs a no-transaction migration that sleeps two seconds, then `create index concurrently`; migrator B starts half a second in. The Postgres test file takes turns for this reason (`crates/kiseri-postgres/tests/migration.rs`, `TURN`). Two migrators racing is the case the lock exists for, and `create index concurrently` is the case `NO TRANSACTION` exists for, so the pair is likely in a rolling deploy.
  plan: Option 2, built. `PostgresAdapter::acquire_migration_lock` polls `pg_try_advisory_lock` and sleeps on the server with `select pg_sleep(0.1)` between attempts, an hour at most (`crates/kiseri/src/dialect/postgres/postgres_adapter.rs`). Evidence: `a_waiting_migrator_does_not_deadlock_create_index_concurrently` (`crates/kiseri-postgres/tests/migration.rs`) fails with `40P01` on the blocking statement and passes on the loop. Option 1 (the blocking statement) is rejected. The test mutex of that file stays, for reasons that are not this deadlock (see `issue-00004`).
  trigger: none; the owner picked Option 2 and it changed P6 of plan-00003.
