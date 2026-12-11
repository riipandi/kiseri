# Laravel for Rust: migration design

updated: 2026-12-11T20:00:00+07:00

Read from `laravel/rust-framework` commit `d1b762b2e751cedef36be5c268ab1aca95408706` (2026-12-10), version 0.3.0. It uses the same drivers kiseri chose (`tokio-postgres`, `rusqlite`), so its answers to "Rust cannot load migrations at runtime" carry over.

## What it does

- **Forward-only.** No `down`, no rollback command. The macro rejects a file with `up` or `down` (`macros/database/src/migrations.rs`); `docs/migrations.md` says a change is undone with a new migration.
- **Declaration.** One file per migration in `database/migrations/`, named `YYYY_MM_DD_HHMMSS_name.rs`, holding one free function. The parameter type picks the mode: `migrate(tx: &mut Transaction)` runs the migration and its row in one transaction; `migrate(db: &Connection)` runs without one (for `CREATE INDEX CONCURRENTLY`), writing the row after success. Modeled as `Step::{Transaction, Connection}` in `crates/database/src/db/migrations.rs`.
- **Discovery.** `migrations!(fn migrations = "database/migrations")` is a proc macro that scans the directory at compile time, mounts each file with `#[path = "…"] mod __N;`, parses it with `syn`, and emits the list. The app's `build.rs` needs `cargo::rerun-if-changed=database/migrations`. The name is the file stem; duplicate names fail at startup. Seeders use `inventory` instead.
- **Table.** `migrations(id, migration, batch)`. Each run takes `max(batch) + 1`. Pending means registered but not recorded, sorted by name; out-of-order files still run. `batch` is shown in `migrate:status` only.
- **CLI.** Compiled into the user's binary (`./app migrate`): `make:migration` (stub from the name: `create_x_table`, `add_y_to_x_table`), `migrate`, `migrate:fresh` (drops every object, skipping extension-owned ones on Postgres), `migrate:status` (`ran`, `pending`, `pending, out of order`, `ran, not registered`), `schema:dump`, `db:seed`. Confirms in production.
- **No lock.** The docs say to run `migrate` from one deploy step.
- **Dry run.** Schema changes expose `to_sql()`; SQLite table rebuilds error there because they read the live table.
- **Schema builder.** A Laravel `Blueprint` (`crates/database/src/db/schema/blueprint.rs`); one compiler with a `match` on the driver (`compile.rs`), plus a SQLite table-rebuild path (`sqlite.rs`).

## What kiseri takes

| Idea | Verdict | Why |
| --- | --- | --- |
| Compile-time directory macro for Rust migrations (`#[path]` mounting, `rerun-if-changed`) | adopt | Deterministic order, no linker tricks, the file name is the identity |
| A `batch` column | adopt, and use it | Enables "roll back the last batch", which Kysely lacks |
| Per-migration transaction choice | adopt as a flag | Handles `CONCURRENTLY` without a global `disableTransactions` |
| `to_sql()` dry run | adopt | Kysely's `.compile()` already gives it; flag SQLite rebuild steps |
| Status vocabulary | adopt | Matches Kysely's ordering check |
| Postgres drop-all catalog query for `fresh` | adopt later | Dev-only command, confirm unless `--force` |
| Forward-only | reject | Kysely has an optional `down`; keep parity |
| No lock | reject | Keep Kysely's lock table and Postgres advisory lock |
| Full Blueprint breadth, `pg_dump` squashing | reject for v1 | Out of scope for a query builder |

The migration format, CLI placement, and rollback granularity are open owner decisions (`architecture.md`, "Open decisions").
