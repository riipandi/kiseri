# SQLx: what kiseri borrows

updated: 2026-12-11T23:00:00+07:00

Read from `transact-rs/sqlx` commit `8d44fea7e6dc80c91b4b7811f269bd38818b19e3` (2026-12-04), version 0.9.1. The owner's direction (2026-12-11): learn from SQLx, but stay closer to Kysely. Where the two conflict, Kysely wins; SQLx wins only where Kysely is silent or weaker.

## Facts

- **Layout.** `sqlx-core` (traits, pool, `Any`, migrator, `QueryBuilder`, `sqlx.toml`), one crate per driver, `sqlx-macros(-core)`, `sqlx-cli`, and a facade `sqlx` whose features fan out with `crate?/feature` (`Cargo.toml:63-165`). Runtime and TLS are feature matrices.
- **Type-level backend.** `Database` (`sqlx-core/src/database.rs:72-110`) is a marker trait with about a dozen associated types; `Executor<'c>` (`executor.rs:53`) is implemented for a connection, a pool, and a transaction. `Encode`/`Decode`/`Type` are per type and per backend.
- **Dynamic backend.** `Any`: an object-safe `AnyConnectionBackend` returning boxed futures (`any/connection/backend.rs:8`), drivers registered as function-pointer structs (`any/driver.rs:27`), values erased into `AnyValueKind` (`any/value.rs:11`). This is the part closest to Kysely's runtime `Dialect`.
- **Transactions.** An RAII guard; `Drop` cannot await, so it queues a rollback that the next use flushes (`transaction.rs:265-279`, `sqlx-postgres/src/transaction.rs:69`). Nesting uses a depth counter and `SAVEPOINT _sqlx_savepoint_{n}`.
- **`FromRow` derive** with `rename`, `rename_all`, `default`, `flatten`, `skip`, `try_from`, `json` (`sqlx-macros-core/src/derives/attributes.rs:169-183`).
- **SQLite.** One OS thread per connection owning the handle, a bounded `flume` command channel, `oneshot` replies, and a bounded row channel for streaming (`sqlx-sqlite/src/connection/worker.rs`).
- **`QueryBuilder`** (`query_builder.rs`) is a `String` plus arguments (`push`, `push_bind`, `separated`): no tree, no plugins, no identifier quoting. It is Kysely's `sql` tag and nothing more.
- **Migrations.** `migrate!` embeds files with `include_str!` (`sqlx-macros-core/src/migrate.rs:91-138`); `sqlx migrate build-script` adds `rerun-if-changed`. Files `<version>_<desc>.sql` or `.up.sql`/`.down.sql`; `-- no-transaction` opts out of the transaction. Table `_sqlx_migrations(version, description, installed_on, success, checksum, execution_time)`; SHA-384 checksums; a row with `success = false` makes the database dirty; a changed checksum fails the run (`migrate/migrator.rs:227-290`). Postgres takes an advisory lock keyed on the database name; SQLite takes none.
- **CLI.** `database create|drop|reset|setup`, `migrate add|run|revert|info|build-script|skip`, `prepare [--check]`. Config: `DATABASE_URL` from the environment or `.env`, optional `sqlx.toml`.
- **`query!`** describes literal SQL against a live database (or the `.sqlx/` offline cache). A builder chain is not literal SQL, so the mechanism does not fit kiseri.
- **Errors.** `#[non_exhaustive] Error` (`error.rs:32-132`): `Database(Box<dyn DatabaseError>)`, `RowNotFound`, `ColumnNotFound`, `ColumnDecode`, `PoolTimedOut`, `Migrate(Box<MigrateError>)`, and more. `DatabaseError` has `message`, `code` (SQLSTATE), `constraint`, `table`, `kind()` (unique, foreign key, not null, check), and downcasting (`error.rs:213-273`).
- **Rows.** `try_get` by `usize` or `&str` checks the type and fails per column; `try_get_unchecked` skips the check (`row.rs:112-160`). `Any` fails the whole row on one unsupported column, which covers uuid, timestamps, json, numeric, and arrays (`sqlx-postgres/src/any.rs:187-211`).
- **Pool defaults.** 10 connections, 30 s acquire timeout, 10 min idle, 30 min lifetime, test before acquire (`pool/options.rs:143-166`). Dropping a pooled connection spawns a task, which needs a live runtime.
- **SQL safety.** Queries take `SqlSafeStr`, implemented for `&'static str`; a dynamic string needs `AssertSqlSafe(...)` (`sql_str.rs:47-74`).

## Verdicts

| SQLx idea | Verdict | Why |
| --- | --- | --- |
| Driver crates plus a facade whose features fan out | adapt later | A `kiseri` facade with `sqlite`/`postgres` features is possible once there is something to re-export (`architecture.md`, D1) |
| Runtime and TLS feature matrix | reject | tokio only; tokio-postgres handles TLS |
| `Database` marker trait, `Executor<'c>` over handles | reject | Kysely keeps the dialect a runtime object and one `QueryExecutor` |
| `Any`-style object-safe backend and value enum | adopt as the main design | It is Kysely's model (`architecture.md`, D4, D5) |
| A pool | adapt | Use an existing pool behind `Driver` for Postgres; SQLite has one connection |
| RAII transaction with a queued rollback on drop, savepoints by depth | adopt | Safety net under Kysely's `transaction().execute` and `startTransaction` |
| `FromRow` derive and its attributes | adopt | Decoding from kiseri's dynamic row |
| `Encode`/`Decode`/`Type` | adapt | `ToValue`/`FromValue` against `Value` |
| SQLite worker thread with channels | adopt | A rusqlite connection on its own thread, tokio `mpsc` and `oneshot`, a bounded row channel |
| `QueryBuilder` as the main API | reject | Kysely's `sql` becomes a raw node with parameters, embeddable in builders and visible to plugins |
| Checksums, dirty detection, `no-transaction` directive | adopt | Kysely has none; they add integrity without changing Kysely's API |
| Postgres advisory lock | adopt | Kysely does the same on Postgres |
| `database create|drop|reset` CLI commands | adopt | kysely-ctl lacks them |
| One `#[non_exhaustive]` error enum with a `DatabaseError` trait (`code`, `constraint`, `kind`) | adopt | Kysely passes driver errors through; users need to match a unique violation |
| `SqlSafeStr` / `AssertSqlSafe` for raw SQL | adopt (`architecture.md`, D15) | stricter than Kysely's `sql.raw` |
| `Any`'s whole-row decode failure | reject | decode per column |
| `query!` and offline mode | reject the mechanism | Typed layer comes from introspection codegen; keep the "committed artifact plus `--check` in CI" habit |
