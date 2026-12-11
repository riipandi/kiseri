# Architecture

updated: 2026-12-11T20:00:00+07:00

Decisions with their reasons and rejected alternatives. Kysely's design is the default; a record here explains each place kiseri differs. Research behind them: `research/`.

## Target shape

```text
kiseri (core)
  builders ── select_from / insert_into / update_table / delete_from / schema
     │            closures take an ExpressionBuilder (`|eb| eb.cmp("w.house_id", "=", 1)`)
     ▼
  Node (AST)    one enum family, owned and `Clone`
     ▼
  plugins       Transformer trait over Node, then a result transform
     ▼
  QueryCompiler trait + DefaultQueryCompiler (hooks: placeholder, quote_ident, auto_increment, …)
     ▼
  CompiledQuery { sql, parameters: Vec<Value> }
     ▼
  QueryExecutor ── Dialect { driver, compiler, adapter, introspector }
                       Driver ── Connection ── QueryResult { rows, rows_affected, last_insert_id }
  Migrator      lock, batches, results returned as MigrationResultSet

  dialects      every compiler, adapter, and introspector: SQLite (`?`), Postgres (`$n`)

kiseri-sqlite    driver: rusqlite on a dedicated thread, one connection + mutex
kiseri-turso     driver: turso (Turso's Rust SQLite), SQLite compiler
kiseri-postgres  driver: tokio-postgres pool, advisory-lock migrations
kiseri-cli       the `kiseri` binary (Homebrew tap, cargo-binstall, crates.io)
```

This is the plan, not the tree: only the crate scaffolds exist (`shape.md`).

## Decisions

### D1. Five crates: `kiseri`, `kiseri-sqlite`, `kiseri-turso`, `kiseri-postgres`, `kiseri-cli` (owner, 2026-12-11)

Folders match package names under `crates/`. The binary is `kiseri`; `cargo install kiseri-cli` installs it under that name.

Rejected: a `kiseri-core` plus `kiseri` facade crate (an extra crate before there is anything to re-export); short folder names (`crates/core`) that differ from the package names.

### D2. Drivers: `tokio-postgres`, `rusqlite`, and `turso`; runtime `tokio` (owner, 2026-12-11)

Closest to Kysely's driver model: cursors for `stream`, a cancel token for `cancelQuery`, and SQLite as one connection behind a mutex (`dialect/sqlite/sqlite-adapter.ts`). `rusqlite` is synchronous, so the SQLite driver runs it on a dedicated blocking thread.

Turso uses the `turso` crate, Turso's Rust rewrite of SQLite (async, embedded; still beta, remote Turso Cloud support limited). Rejected for Turso: `libsql` (today's Turso Cloud client, stable, remote and embedded replicas), and both behind features (two drivers from the start).

Rejected: `sqlx` for both (fast MVP, but heavy, its own `Encode`/`Arguments` model to map `Value` onto, and its `query!` pulls users away from the builder); no driver at all in the first phases (the `Driver` trait still lands first, so this stays possible).

### D3. Untyped builder first, typed layer opt-in later (owner, 2026-12-11)

The builder takes strings (`"wizard as w"`, `"w.first_name"`) and produces the same nodes Kysely does; rows decode into a user type through a `FromRow`-style trait or into a dynamic row. Kysely's own core is untyped at runtime, and migrations use `Kysely<any>`, so this layer is never throwaway. A later typed layer (`#[derive(Table)]` column types and expressions, plus `kiseri codegen` from the introspector) produces the same nodes.

Rejected: typed-first in Diesel's style (heavy compile times and error messages, the slowest path to an MVP); dynamic only (gives up the main reason people pick Kysely).

### D4. A closed `Value` enum for parameters

`Null`, `Bool`, `I64`, `F64`, `Text`, `Bytes`, `Json`, and feature-gated date, time, and UUID variants. Plugins, the CLI, and `dyn Dialect` all need one parameter type; each driver maps it to its own binding.

Rejected: generic `T: Encode` binding (driver-specific, breaks object safety).

### D5. Object-safe async traits

The CLI picks the dialect at runtime, so `Dialect`, `Driver`, and `Connection` are usable as `Box<dyn …>`: methods return boxed futures and take no generic parameters. A generic `Kysely<D>`-style front can still wrap them.

### D6. Transactions: Kysely's two forms over one RAII guard

Kysely has both `db.transaction().execute(|trx| …)` and `db.startTransaction()` (a `ControlledTransaction` with `commit`, `rollback`, and savepoints); kiseri keeps both names. Underneath is one guard that rolls back on drop. `Drop` cannot await, so the guard marks the connection and the rollback runs before its next use, as SQLx does (`research/sqlx.md`).

Rejected: the guard alone (drops Kysely's main form); SQLx's `Executor<'c>` over connection, pool, and transaction (lifetime-heavy; Kysely routes all three through one executor).

### D7. Compilers, adapters, and introspectors live in `kiseri`; driver crates hold drivers only (owner, 2026-12-11)

Kysely ships every dialect's compiler in the `kysely` package, and third-party dialects (libSQL among them) add only a driver. kiseri does the same: `kiseri` holds `DefaultQueryCompiler`, the SQLite and Postgres overrides, both adapters, and both introspectors; `kiseri-sqlite` and `kiseri-turso` both use the SQLite compiler with no copy and no dependency between them.

Rejected: `kiseri-turso` depending on `kiseri-sqlite` (pulls rusqlite into Turso users, breaks the "no driver depends on another" rule); a separate `kiseri-sqlite-core` crate (one more published crate for no gain over Kysely's layout).

### D8. Migrations: SQL files and Rust code behind Kysely's `MigrationProvider` (owner, 2026-12-11)

Two providers. SQL files (`<name>.up.sql`, `<name>.down.sql`) run from the standalone `kiseri` binary. Rust migrations (`up`/`down` with the schema builder, as Kysely writes them) are embedded at compile time by a `kiseri::migrations!("migrations")` directory macro (Laravel for Rust's `#[path]` mounting plus `rerun-if-changed`) and run from the user's own binary through a `kiseri_cli::run` entry point, because a Rust CLI cannot load compiled code at runtime. Integrity from SQLx (checksums, dirty state, a `no-transaction` marker) is planned; the exact table shape is open decision 3.

Rejected: SQL files only (the schema builder goes unused for migrations); Rust only (the standalone binary could not run migrations).

### D9. Distribution: Homebrew tap, cargo-binstall, crates.io from one tag (owner, 2026-12-11)

A `vX.Y.Z` tag runs `release.yml`: four archives (macOS arm64 and x86_64, Linux arm64 and x86_64 at glibc 2.17), a GitHub Release, the filled formula pushed to `riipandi/homebrew-tap` with `HOMEBREW_TAP_TOKEN`, and `cargo publish --workspace`. `[package.metadata.binstall]` in `kiseri-cli` points cargo-binstall at the same archives.

Rejected: pushing the tap by hand from the `ship` skill, as fmc does (a manual step every release).

## Open decisions

Nothing below is settled; ask the owner before Phase 2.

1. **Who runs Rust migrations.** A `kiseri_cli::run(migrations)` library entry point in the user's binary (the plan in D8), or a generated `[[bin]]` the user adds.
2. **Rollback granularity.** Kysely has none (rollback means all). Options: a `batch` column and "roll back the last batch", plus `--step N`.
3. **Migration table shape.** Kysely's `kysely_migration(name, timestamp)` as is (existing Kysely databases work), or `kiseri_migration` keyed by name with `batch`, `checksum`, `success`, and `execution_time_ms` added (SQLx's integrity checks; breaks exact Kysely compatibility).
4. **CLI config format.** `kiseri.toml` with environments plus `DATABASE_URL` from `.env`, or environment variables only.
5. **Turso remote access.** The `turso` crate is embedded-first; if Turso Cloud (`libsql://`) is needed, add a `libsql` feature to `kiseri-turso` later.
