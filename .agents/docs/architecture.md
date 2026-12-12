# Architecture

updated: 2026-12-12T22:53:11+07:00

Decisions with their reasons and rejected alternatives. Kysely's design is the default; a record here explains each place kiseri differs. Research behind them: `research/`.

## Target shape

```text
kiseri (core, no async runtime)
  Kiseri ── Kiseri::new(dialect) holds the compiler and adapter of its dialect, Clone + Send + Sync
     │       derefs to QueryCreator: select_from / insert_into / update_table / delete_from
     ▼
  builders      take `self`, return `Self`; `where_expr` and `having_expr` take an ExpressionBuilder
     │            (schema builders later)
     ▼
  operation_node  one struct per node kind, RootNode and ExpressionNode as enums, owned and `Clone`
     ▼
  plugins       Transformer over the tree by value, then a result transform (Transformer exists, plugins not yet)
     ▼
  QueryCompiler trait + DefaultQueryCompiler (hooks: placeholder, quote_ident, …)
     │            every input error surfaces here: compile() -> Result
     ▼
  CompiledQuery { sql, parameters: Vec<Value>, query, query_id }
     ▼
  QueryExecutor ── Dialect { driver, compiler, adapter, introspector }
                       Driver ── Connection ── QueryResult { rows, rows_affected, last_insert_id }
  Row           per-column `get::<T>(index | name)`, `FromRow`
  Migrator      per-migration transactions, batches, checksums, advisory lock
  dialects      every compiler and adapter, introspectors later: SQLite (`?`), Postgres (`$n`)

kiseri-macros    #[derive(FromRow)], migrations!(dir), later #[derive(Table)]
kiseri-sqlite    rusqlite on a dedicated std thread, runtime-neutral channels
kiseri-postgres  tokio-postgres + deadpool-postgres (tokio), cancel via control connection
kiseri-turso     turso, SQLite compiler (deferred)
kiseri-libsql    libsql, remote Turso Cloud (deferred)
kiseri-cli       the `kiseri` binary and `kiseri_cli::run` for Rust migrations
```

This is the plan, partly built: `kiseri` has the compile-only half (`Kiseri`, builders, nodes, compilers, adapters, `CompiledQuery`); the executor, drivers, rows, migrator, introspectors, and plugins are not written (`shape.md`).

## Decisions

### D1. Seven crates (owner, 2026-12-11)

`kiseri`, `kiseri-macros`, `kiseri-sqlite`, `kiseri-postgres`, `kiseri-turso`, `kiseri-libsql`, `kiseri-cli`. Folders match package names under `crates/`. The binary is `kiseri`; `cargo install kiseri-cli` installs it under that name. `kiseri-macros` exists because a proc-macro must live in its own crate; `kiseri` re-exports it behind a `derive` feature, as serde and sqlx do. `kiseri-libsql` is the remote Turso Cloud driver, kept apart from `kiseri-turso` so each crate wraps one library.

Rejected: a `kiseri-core` plus facade crate (nothing to re-export yet); remote Turso as a `libsql` feature of `kiseri-turso` (two libraries, and possibly two bundled SQLite builds, behind one crate).

### D2. Drivers and runtime (owner, 2026-12-11)

- **Postgres:** `tokio-postgres` with `default-features = false` plus the features used, pooled by `deadpool-postgres`. Requires tokio: every maintained Postgres pool does. kiseri binds `Value` through its own `ToSql` that matches the server's parameter type, because `i64` binds only to `INT8` (`research/rust-drivers.md`).
- **SQLite:** `rusqlite`, synchronous, owned by a dedicated `std::thread` that takes commands over a channel and streams rows through a bounded channel; runtime-neutral. `Value` converts to `rusqlite::types::Value` and binds with `params_from_iter` (rusqlite 0.44 changed `ToSql`).
- **Turso:** `turso` pinned `=0.8.4` with `default-features = false`: the default build fails on Rust 1.100 and installs a `mimalloc` global allocator. Runtime-neutral.
- **libSQL:** `libsql`, for SQL against a remote Turso Cloud database.
- **Runtime:** `kiseri`, `kiseri-sqlite`, and `kiseri-turso` depend on no async runtime; `kiseri-postgres` requires tokio; `kiseri-cli` runs on tokio.
- **Order:** SQLite and Postgres first. The Turso and libSQL drivers are deferred until both are done (owner, 2026-12-11).

Rejected: `sqlx` (its `Encode` model, and `query!` pulls users from the builder); tokio optional in every crate (a hand-rolled Postgres pool and a feature matrix to test); tokio mandatory in every driver (shuts out other runtimes for no gain on SQLite and Turso); `bb8-postgres` (adapter unreleased for a year).

### D3. Untyped builder first, typed layer opt-in later (owner, 2026-12-11)

The builder takes strings (`"wizard as w"`, `"w.first_name"`) and produces the same nodes Kysely does. Kysely's own core is untyped at runtime, and migrations use `Kysely<any>`, so this layer is never throwaway. A later typed layer (`#[derive(Table)]` plus `kiseri codegen` from the introspector) produces the same nodes.

Rejected: typed-first in Diesel's style (compile times, error messages, slowest path to an MVP); dynamic only.

### D4. A closed `Value` enum for parameters

`Null`, `Bool`, `I64`, `F64`, `Text`, `Bytes`, and feature-gated `Json` (`serde_json`), `Uuid` (`uuid`), and `Date`, `Time`, `DateTime`, `Timestamp` on `jiff` (owner, 2026-12-11; `civil::Date`, `civil::Time`, `civil::DateTime`, `Timestamp`). Features are `json`, `uuid`, `jiff`; none is on by default. Decoding is lenient where SQLite hands back text or blobs: `FromValue` for `serde_json::Value` and the jiff types also parses `Text`, and for `Uuid` also reads 16 `Bytes` or `Text`; a parse error names the type and never echoes the text (`row.rs`). The compiler rejects the new variants as immediate values. Plugins, the CLI, and `dyn Dialect` need one parameter type; each driver maps it to its own binding.

Rejected: generic `T: Encode` binding (driver-specific, breaks object safety); `chrono` (deprecated in rusqlite 0.44); `time` or both (two sets of conversions).

### D5. Object-safe async traits

The CLI picks the dialect at runtime, so `Dialect`, `Driver`, and `Connection` are usable as `Box<dyn …>`: methods return boxed futures and take no generic parameters.

### D6. Transactions: Kysely's two forms over one RAII guard; the callback takes `&mut Transaction` (owner, 2026-12-11)

`db.transaction(async |trx| …)` commits on `Ok` and rolls back on `Err`; `db.start_transaction()` returns a controlled transaction with `commit`, `rollback`, and savepoints. The callback receives `&mut Transaction`, so two queries cannot run concurrently on one transaction: Kysely silently serialises them. Underneath is one guard that rolls back on drop; `Drop` cannot await, so the guard marks the connection and the rollback runs before its next use, as SQLx does. Waiting for the single SQLite connection times out with `Error::ConnectionBusy`: in Kysely, using the outer `db` inside a SQLite transaction callback hangs forever.

Rejected: a clonable `trx` handle as in Kysely (keeps the deadlock); the guard alone (drops Kysely's main form); SQLx's `Executor<'c>`.

### D7. Compilers, adapters, and introspectors live in `kiseri`; driver crates hold drivers only (owner, 2026-12-11)

As Kysely ships every dialect's compiler in `kysely`. `kiseri-sqlite`, `kiseri-turso`, and `kiseri-libsql` share the SQLite compiler with no dependency between them.

Rejected: a driver crate depending on another; a `kiseri-sqlite-core` crate.

### D8. Migrations: SQL files and Rust code, run from the CLI or from the user's application (owner, 2026-12-11)

- **SQL migrations** are one file per migration holding both directions, marked as goose does: `-- +kiseri Up`, `-- +kiseri Down`, `-- +kiseri NO TRANSACTION`, and `-- +kiseri StatementBegin` / `StatementEnd` around a block with inner semicolons (a Postgres function). The `kiseri` binary runs them directly.
- **Rust migrations** (`up`/`down` with the schema builder) are embedded at compile time by `kiseri::migrations!("migrations")`, which mounts each file with `#[path]` and needs `rerun-if-changed`, because a Rust binary cannot load code at runtime.
- **Two ways to run them**, both through the same `Migrator`: from the user's application (`Migrator::new(&db, kiseri::migrations!("migrations")).migrate_to_latest().await`, for example at startup), or from the CLI. For `.rs` migrations the CLI delegates to the user's binary that calls `kiseri_cli::run(...)`, through a configured runner (`runner = "cargo run --bin migrate --"`).

Rejected: SQL only; Rust only; `.up.sql` and `.down.sql` pairs (two files per migration; the owner prefers goose's single file); goose's own `-- +goose` markers (ties kiseri to goose's meaning of each marker).

### D9. Distribution: Homebrew tap, cargo-binstall, crates.io from one tag (owner, 2026-12-11)

A `vX.Y.Z` tag runs `release.yml`: four archives, a GitHub Release, the formula pushed to `riipandi/homebrew-tap` with `HOMEBREW_TAP_TOKEN`, and `cargo publish --workspace` with `CARGO_REGISTRY_TOKEN` (both repository secrets, set 2026-12-11). `[package.metadata.binstall]` points cargo-binstall at the same archives.

Rejected: pushing the tap by hand from the `ship` skill (a manual step every release).

### D10. The CLI parses arguments with `clap`, with shell completions (owner, 2026-12-11)

clap's derive API takes the colon command names (D12) as subcommand names. `clap_complete` backs `kiseri completions <shell>`, and the Homebrew formula calls it to install completions.

Rejected: hand-rolled parsing (does not scale to the command set); no completions.

### D11. Migration file names: a sequential prefix by default, a timestamp on request (owner, 2026-12-11)

Modeled on goose (`pressly/goose` v3.30.2). `<version>_<snake_name>.sql` or `.rs`.

- **Sequential (default):** six digits, `000001_create_wizard_table.sql`; the next number is the highest sequential version on disk plus one, gaps are not filled (goose: `create.go:31-48`, which pads to five).
- **Timestamp:** UTC `YYYYMMDDHHMMSS` (goose layout `20060102150405`, `create.go:29`), picked by `migration:create --timestamp` or `[migrations] naming = "timestamp"`.
- **Version:** the digits before the first `_`, parsed as an integer of at least 1; migrations sort by it numerically, so sequential files sort before every timestamp (goose: `migration.go:363-380`). Both forms may share a folder.
- **Duplicates:** two files with the same version fail discovery, naming both files (goose: `provider_collect.go:72-77`).
- `migration:fix` renumbers timestamp files into the sequence, as goose's `fix` does (`fix.go:25-51`): a sequential file created after timestamp files have run would otherwise sort below them and count as out of order.

Rejected: timestamp as the default (goose's and Laravel's choice); kysely-ctl's millisecond prefix; ordering by byte-wise name.

### D12. CLI commands are `<group>:<verb>` (owner, 2026-12-11)

Namespaced like Laravel's artisan. No alias for kysely-ctl's `migrate make`. `migration:create` picks a create or alter template from the name (`create_wizard_table`, `add_house_id_to_wizard`).

```text
kiseri init
kiseri migration:create <name> [--timestamp] [--rust]
kiseri migration:run [--seed] [--allow-unordered]
kiseri migration:rollback [--step N | --to <name>]
kiseri migration:reset
kiseri migration:fresh [--seed]
kiseri migration:status
kiseri migration:fix
kiseri seed:create <name> [--rust]
kiseri seed:run [--only <name>]
kiseri database:create
kiseri database:drop
kiseri database:reset
kiseri sql "<query>"
kiseri completions <shell>
```

Rejected: kysely-ctl's nested subcommands (`migrate make`); flat hyphenated verbs (`create-migration`); a core-only first command set.

### D13. Builders take `self` by value (owner, 2026-12-11)

Each method consumes the builder and returns `Self`: no copy along a chain, and `.clone()` where a user branches a base query. Plugins take and return `Node` by value; each `compile` uses fresh compiler state. Kysely's frozen objects share subtrees instead (`research/kysely.md`, "Builder cost").

Rejected: `Arc`-shared nodes (an allocation per node for cheaper branching only); `&mut self` builders (break closures and sub-builders).

### D14. Builders never fail; `compile()` reports every input error (owner, 2026-12-11)

Unknown operators, malformed references, invalid data types, and empty shapes (an insert with no values, an update with no `set`) are collected and returned by `compile()` (and so by `execute()`). Kysely throws some at call time, some at compile time, and never checks shapes.

Rejected: `Result` from every builder method (noisy chains); Kysely's mix (Rust would need panics).

### D15. Raw SQL takes a `&'static str` or an explicit `AssertSqlSafe` (owner, 2026-12-11)

`sql::raw("now()")` accepts a string literal; a dynamic string compiles only as `sql::raw(AssertSqlSafe(s))`, as SQLx 0.9's `SqlSafeStr` does. Values still bind as parameters and identifiers still pass through quoting. Kysely's `sql.raw` takes any string and is its one injection path.

Rejected: any `impl Into<String>`, as in Kysely.

### D16. String references parse strictly (owner, 2026-12-11)

`"t as a"` (any case of `as`), `"t.c"`, and `"s.t.c"` parse into typed nodes; ambiguous input (`"a.b.c"` as a table, `"a as b as c"`) is a `compile()` error. Kysely silently drops the extra part and treats `"a AS b"` as one identifier (`table-parser.ts:132-153`). A name containing a dot goes through `sql::id`. Kysely's deprecated `orderBy('col asc')` string form (`order-by-parser.ts:113-121`, removal planned for v0.29) is not accepted: the direction is a separate argument.

Rejected: Kysely's exact behavior.

### D17. Operators are an `Op` enum that also parses from a string (owner, 2026-12-11)

`Op::Gte` or `">="`; strings parse at compile time against Kysely's operator list (`operator-node.ts:135`); `Op::Custom(raw)` covers the rest.

Rejected: `&str` validated at runtime only.

### D18. Empty `in` lists and `= None` are rewritten by the compiler (owner, 2026-12-11)

`in ()` compiles to `1 = 0` and `not in ()` to `1 = 1`; `= None` compiles to `is null` and `<> None` to `is not null`. Kysely emits `in ()` (invalid on Postgres) and binds `= NULL` (never true) unless the user installs `HandleEmptyInListsPlugin` or `SafeNullComparisonPlugin`.

Rejected: Kysely's output with opt-in plugins; rewriting `in ()` only.

### D19. Streams are `futures_core::Stream` (owner, 2026-12-11)

`.stream()` returns `impl Stream<Item = Result<Row>>`: runtime-neutral and usable with any combinator crate.

Rejected: a tokio `mpsc::Receiver` (ties a public type to tokio); a kiseri-only `next_chunk()` handle.

### D20. Query cancellation follows Kysely in full on SQLite and Postgres (owner, 2026-12-11)

Dropping a future cancels on the client side. Kysely's `inflightQueryAbortStrategy` (`ignore query`, `cancel query`, `kill session`) is supported from the first execution phase: Postgres through `pg_cancel_backend` and `pg_terminate_backend` on a control connection, SQLite through rusqlite's `InterruptHandle`. Turso and libSQL get it with their drivers (turso 0.8.4 has no interrupt).

Rejected: drop-only first, strategies later.

### D21. One `Error` enum and a `DatabaseError` trait, written with `thiserror` (owner, 2026-12-11)

`kiseri::Error` is `#[non_exhaustive]`: `NoResult`, the compile errors (D14), `Database(Box<dyn DatabaseError>)`, transaction aborted or committed, `ConnectionBusy`, and migration errors. `DatabaseError` exposes `message`, `code` (SQLSTATE), `constraint`, `table`, and `kind()` (unique, foreign key, not null, check), as SQLx's does. Kysely passes driver errors through with no code abstraction.

Rejected: hand-written impls (same API, more code); error types per crate.

### D22. Query logging through `tracing`, behind an optional feature (owner, 2026-12-11)

An event per query with the SQL, duration, and row count; parameter values only when enabled explicitly, because they can carry personal data. Kysely takes a `log` callback instead.

Implemented (feature `tracing` on `kiseri`; the driver crates have none, since the executor in core emits): one event on target `kiseri::query` per `QueryContext::execute` and per stream end (`crates/kiseri/src/query_log.rs`), `DEBUG` on success and `ERROR` on failure, with `sql`, `duration_ms`, `rows`, `affected_rows`, `query_id`, `outcome`. `parameters` appears only after `Kiseri::log_parameters(true)`, and the error message is never logged (a database can echo parameter values in it). The duration covers the driver call, not the connection wait; a stream's covers the whole read, including the consumer's pauses, and a stream dropped early emits nothing. Transaction commands and acquire failures emit no event.

Rejected: a Kysely-style callback; the `log` crate.

### D23. Rows decode per column; `#[derive(FromRow)]` maps them to structs (owner, 2026-12-11)

`row.get::<T>(index | "name")` returns a `Result` per column, naming the column that failed; `FromRow` takes SQLx's attributes (`rename`, `rename_all`, `default`, `flatten`, `try_from`, `json`). SQLx's `Any` fails the whole row on one unsupported column.

`#[derive(FromRow)]` is in `kiseri-macros` (`crates/kiseri-macros/src/from_row.rs`), re-exported by `kiseri` behind `derive`, and its attributes live in the `kiseri` namespace (`#[kiseri(rename_all = "camelCase")]`). Where it differs from SQLx:

- Only structs with named fields; a tuple struct, an enum, or a union is a compile error at the item. SQLx's `skip` is not supported (kiseri has no per-field skip use yet).
- `default` is per field and fills a missing column only; a column that is present but fails to decode is still an error. SQLx's container-level `default` is not supported.
- `flatten` reads the inner type through its own `FromRow` and combines only with `default`; `json` and `try_from` exclude each other, and a conflict is a compile error at the attribute.
- `try_from = "Src"` reads the column as `Src` and calls `TryFrom<Src>`; the error's `Display` becomes `Error::Decode`'s message. There is no `Option` special case.
- `json` reads the column as `serde_json::Value` (SQL `NULL` is JSON null, so only `Option<T>` fields accept it) and calls `serde_json::from_value`; its message names the target type and never the data. It needs kiseri's `json` feature, and reaches `serde_json` through the hidden `kiseri::__private` module so a user crate needs no `serde_json` dependency; the field type brings its own `serde::Deserialize`, so kiseri has no `serde` dependency.
- `lowercase` and `UPPERCASE` change case only and keep underscores, as SQLx does; the other rules split on `_`.
- The generated code names the core crate as `::kiseri`, so tests of the derive are integration tests (`crates/kiseri/tests/from_row.rs`) and doc tests; `extern crate self as kiseri` would clash with the private `kiseri` module. The compile-fail cases are doc tests (`trybuild` is not approved), in `crates/kiseri/src/row.rs`.

Rejected: `Vec<Value>` plus a name map.

### D24. The migration table is `kiseri_migration`, with no lock table (owner, 2026-12-11)

```sql
create table kiseri_migration (
  name              varchar(255) primary key,
  version           bigint not null,
  batch             integer not null,
  checksum          varchar(64) not null,
  executed_at       timestamp not null,
  execution_time_ms integer not null
);
```

Locking: Postgres `pg_advisory_lock`, SQLite its single connection. Kysely creates `kysely_migration_lock` but neither adapter reads it (`research/kysely.md`, "Migrator details"). A database migrated by Kysely needs a one-time conversion.

Rejected: Kysely's tables as they are (no batches or checksums); SQLx's table (no batches, keyed by version).

### D25. Rollback undoes the last batch (owner, 2026-12-11)

A batch is every migration one run applied. `migration:rollback` undoes the last batch, `--step N` the last N migrations, `--to <name>` back to a migration (Kysely's `migrateTo`), and `migration:reset` all. The `Migrator` API has the same operations. Kysely has no batches; kysely-ctl requires `rollback --all` and its source expects batches.

Rejected: one migration per command (SQLx `revert`); all at once (kysely-ctl).

### D26. One transaction per migration, recorded inside it (owner, 2026-12-11)

Each migration and its `kiseri_migration` row commit together, so a crash never leaves applied, unrecorded DDL (Laravel's gap). `-- +kiseri NO TRANSACTION` or the Rust equivalent opts a migration out (`CREATE INDEX CONCURRENTLY`). Kysely 0.29 wraps the whole run; 0.30-beta adds a `per-migration` mode.

Rejected: one transaction for the whole run (one `CONCURRENTLY` turns transactions off for all); a configurable `transaction_mode`.

### D27. Out-of-order and missing migrations are errors (owner, 2026-12-11)

A pending migration below the latest applied one fails the run, naming the file, unless `--allow-unordered` or `allow_unordered = true`; an applied migration whose file is gone fails too. Matches Kysely and goose.

Rejected: running it silently in the next batch (Laravel).

### D28. Checksums for SQL and Rust migrations (owner, 2026-12-11)

SHA-256 of the file text, stored in `checksum`; for `.rs` files the macro reads the source text at compile time. A changed applied migration fails the run; `--ignore-checksum` overrides it for an emergency fix. Kysely and goose have no check; SQLx uses SHA-384.

Rejected: SQL files only; no checksums.

### D29. Seeds are untracked and run in name order (owner, 2026-12-11)

`seeds/` holds `.sql` or `.rs` files; `seed:run` runs all of them in name order, each in a transaction, stopping at the first error, so a seed must be safe to repeat. `--only <name>` runs one; `migration:run --seed` and `migration:fresh --seed` chain them. kysely-ctl runs seeds in directory order.

Rejected: a `kiseri_seed` table that runs each seed once (turns seeds into data migrations).

### D30. Configuration: an optional `kiseri.toml` plus the environment (owner, 2026-12-11)

`kiseri.toml` is found by walking up from the working directory; every key has a default except the connection URL, which comes from `DATABASE_URL` (the environment or a `.env` file read by kiseri's own parser) or `--database-url`. Values may reference `${VAR}`. Keys: `database_url`, `[migrations] dir, table, naming, allow_unordered, runner`, `[seeds] dir`. kysely-ctl loads a TypeScript module, which a Rust binary cannot.

Rejected: environment variables only; `kiseri.config.json` (no comments, unusual in Rust); `dotenvy` (last release March 2023).

### D31. Destructive commands confirm unless the database is local (owner, 2026-12-11)

`migration:fresh`, `migration:reset`, `database:drop`, and `database:reset` run at once against `localhost`, `127.0.0.1`, a Unix socket, or a SQLite file. Against any other host they print the host and database and ask the user to type the database name; `--force` skips the prompt, and a non-interactive run without `--force` fails. Laravel keys the prompt on `APP_ENV=production`, which kiseri does not have.

Rejected: always confirm; never confirm.

### D32. The CLI is path-aware for monorepos: one `kiseri.toml` per app (owner, 2026-12-11)

A Cargo workspace may hold several apps, each with its own database, migrations, and migrate binary. Each app keeps its own `kiseri.toml`; the CLI uses the nearest one found walking up from the working directory, as rustfmt and SQLx do.

- `-c, --config <file>` names a config file; `-C <dir>` runs as if started in `<dir>`. Both are global flags.
- Every path in a config (`[migrations] dir`, `[seeds] dir`, the `.env` file) resolves against the directory holding that `kiseri.toml`, never the working directory. The `.env` beside the config wins over one higher up.
- The Rust migration runner runs with that directory as its working directory; in a workspace it names the package (`runner = "cargo run -p hogwarts-api --bin migrate --"`).
- `kiseri::migrations!("migrations")` resolves its path against the calling crate's `CARGO_MANIFEST_DIR`, so the same folder works from the app's binary and from the CLI.
- `kiseri init` writes `kiseri.toml` into the working directory (or `-C`), so each app is initialised in its own folder.

Rejected: one root `kiseri.toml` with `[apps.<name>]` tables and `--app` (the root file grows with every app); both forms (two discovery rules to document and test).

### D33. Migrations are a library first; the CLI's commands are reusable building blocks (owner, 2026-12-11)

- `kiseri::Migrator` carries every operation (`migrate_to_latest`, `migrate_up`, `migrate_down(n)`, `migrate_to(name)`, `rollback_batch`, `reset`, `status`) and returns results instead of printing. It takes hooks that run before and after each migration (`on_migrating`, `on_migrated`, `on_failed`), for logging, notifications, or metrics.
- `kiseri-cli` is a library as well as the `kiseri` binary. It exports the clap command types (`MigrationCommand`, `SeedCommand`, the `database:` group) that a user can `#[command(flatten)]` into their own clap CLI beside their own commands, a `Context` (config discovery per D32, the connection, the embedded migrations, the hooks), and `execute(cmd, &ctx)`, which runs a command with the same output, confirmation guard (D31), and exit codes as `kiseri`.
- `kiseri_cli::run(migrations)` is a thin wrapper over those pieces for a user binary that wants exactly kiseri's commands.
- The binary target keeps `doc = false`; the library documents as `kiseri_cli`.

Rejected: the `Migrator` API alone (every user rewrites flags, output, and the guard); exported commands without hooks (users wrap `execute` to observe single migrations).

### D34. Compiler hooks are a stateless trait; each compile writes into a private printer (2026-12-12)

`DefaultQueryCompiler` is a trait whose provided methods are Kysely's hooks (`get_left_identifier_wrapper`, `get_right_identifier_wrapper`, `get_current_parameter_placeholder`, `sanitize_identifier`, `sanitize_string_literal`, `append_immediate_value`, `visit_default_insert_value`); a dialect implements it for a unit struct and overrides what Kysely's subclass overrides, and a blanket impl makes it a `QueryCompiler`. The SQL and parameters of one call live in a private `Printer`, so the compiler is `&self`, `Send + Sync`, and shared by every query of a `Kiseri` (D13). As in Kysely the default placeholder is `$n` and `SqliteQueryCompiler` overrides it with `?`; Postgres overrides only `sanitize_identifier`. A query node wraps itself in parentheses unless it is the root or the direct child of a parenthesis (an `insert`, `update`, or `delete` also under raw SQL), as Kysely's `parentNode` checks do.

Where kiseri differs from Kysely:

- The shape checks of D14 run in the compiler: `select` with no selection (Kysely emits `select from "t"`), `insert` with no rows and no `default values`, and `update` with no `set` return `Error::EmptySelection`, `EmptyInsert`, and `EmptyUpdate`. A subquery is checked as well.
- The D18 rewrites apply to the right operand only, as `SafeNullComparisonTransformer` does, and add `==`; `is null` is written as text, where Kysely's plugin would bind the null (`"x" is $1`, a syntax error on Postgres). The node keeps what the caller wrote.
- An immediate value with no literal form (bytes, a float that is not finite) returns `Error::InvalidImmediateValue`; Kysely throws. `Value::Text` is quoted as a string literal, as Kysely's `appendImmediateValue` does.
- `OperationNodeVisitor` returns nothing, so the printer does not implement it: its methods return `Result`.

Rejected: a struct with a hook trait object (a second public trait for the same job); a `Mutex`-guarded shared buffer (Kysely's field state, unsafe to share); the printer implementing `OperationNodeVisitor` with the first error stored in a field.

### D35. Builder inputs are typed carriers where Kysely overloads on runtime shape (owner, 2026-12-12)

Kysely's builders take a string, an array, an object, an expression, or a callback in the same argument. Rust has no overloads, so each such argument takes a small public trait, and a value stays a bound parameter whichever carrier brings it:

- `IntoOperand` (`rhs` of `where_`, `having`, `eb.cmp`, `set`): a scalar, `Value`, `Option<T>` (`None` binds null), a list (`Vec<T>`, `[T; N]`, `&[T]`), an `Expression`, a `Vec<Expression>`, or a `SelectQueryBuilder`. A `Vec<u8>` is a list of integers; bytes are `Value::Bytes`.
- `IntoReference` (`lhs`, `not`, `exists`, `order_by`, `set` column): a `column`, `table.column`, or `schema.table.column` string, an `Expression`, or a subquery.
- `IntoNames` (`select`, `returning`, `group_by`, `columns`, `sql::id`): one name or a list.
- `IntoRows` (`insert_into(..).values(..)`): one row or several, a row being `[(column, value.into())]` or a `Vec` of such pairs. The columns are those named in any row in order of first appearance; a row that omits one writes `default` (`null` on SQLite, as Kysely's SQLite compiler does), and a repeated column keeps its last value.
- `IntoOrderBy` (`order_by`): a reference alone sorts in the database's default order; `(reference, "asc" | "desc")` or `(reference, OrderByDirection)` sets one. A direction string other than `asc` and `desc` is `Error::InvalidOrderDirection` from `compile()`.
- `Expression`: what `ExpressionBuilder` and the `sql` helpers return, one type where Kysely has `Expression`, `ExpressionWrapper`, and `RawBuilder`. It carries the first input error to the query that uses it.
- `sql::IntoRawSql`: `&'static str` and `AssertSqlSafe<T: Into<String>>` only (D15). Users cannot implement it for `String` (orphan rule).
- An operator is `impl TryInto<Op>`: an `Op`, or a `&str` through `TryFrom<&str> for Op`; `From<Infallible> for Error` lets `Op` itself satisfy the bound (D17).

Where kiseri differs from Kysely:

- `eb.lit` and `sql::lit` accept numbers, booleans, and null; text or bytes give `Error::InvalidImmediateValue` from `compile()`, where Kysely's `eb.lit` throws and `sql.lit` inlines any value.
- `sql::join(items, separator)` always takes the separator; Kysely defaults it to `, `.
- `limit` and `offset` take `impl Into<i64>` and bind it; Kysely takes a value expression.
- The join callback (`innerJoin(table, cb)`), many-column `set(obj)`, and aliased expressions in `select` are not built; they wait for roadmap Phase 4 or a use. Chained `.set()` covers many columns.

Rejected: a `row!` macro now (a macro design of its own; arrays of pairs read well enough); Kysely's object-literal overloads (no Rust equivalent that keeps types simple); one `IntoFilter` trait for the whole `where_` call (P2 of the plan: tuples read poorly and the errors confuse); sealing the traits (a user newtype may implement `IntoOperand`, and `IntoRawSql` is protected by the orphan rule).

### D36. `Kiseri` exists from the first release, with compile-only dialects (owner, 2026-12-12)

`Kiseri::new(PostgresDialect::compile_only())` and `SqliteDialect::compile_only()` build an instance that compiles and cannot run. The instance holds the compiler and adapter its `Dialect` creates behind `Arc`s, is `Clone + Send + Sync`, and dereferences to `QueryCreator`, which carries `select_from`, `insert_into`, `update_table`, and `delete_from` (Kysely's `Kysely extends QueryCreator`, `kysely.ts`). Each builder clones the `Arc`s of its instance, so `.compile()` takes no argument, as Kysely's builders reach the compiler through their executor. The `Dialect` trait is object-safe (D5) and has `create_query_compiler` and `create_adapter` only; the driver method arrives with the first execution phase, a breaking change accepted before 1.0, and `execute()` joins the builders then without changing what is shipped here. This is Kysely's `DummyDriver` pattern (`driver/dummy-driver.ts`, "create Kysely instances solely for building queries"), with the dialect carrying the "no driver" fact in its constructor name.

Rejected: free builders with `.compile(&compiler)` (two ways to start a query once execution exists, and a compiler argument on every call); a `Kiseri` without a dialect for compile-only use (no way to pick the SQL flavor).

### D37. Two methods where Kysely overloads one (owner, 2026-12-12)

Kysely's `where` takes `(lhs, op, rhs)` or a callback `(eb) => expression`. Rust has no overloads, so there is a method for each: `where_(lhs, op, rhs)`, `where_ref(lhs, op, rhs_ref)`, and `where_expr(|eb| …)`; likewise `having`, `having_ref`, `having_expr`. The names `where_ref` and `having_ref` are Kysely's. Further choices of the same kind:

- The join callback form (`innerJoin(table, cb)` with a `JoinBuilder` and `on`, `on_ref`, `on_expr`) is not built; the three-argument join forms (`inner_join("house as h", "h.id", "w.house_id")`) cover the tests. The callback waits for roadmap Phase 4 (name to settle with the owner).
- `order_by` takes `impl IntoOrderBy` (D35): a reference alone, or a `(reference, direction)` pair. Kysely's deprecated string form `'col asc'` is not accepted (D16).
- `set` takes one column and a value and is chained for several: `update_table("wizard").set("first_name", "Harry").set("last_name", "Potter")`. Kysely's `set({ … })` and `set_many` wait for a use.
- An expression built outside a `where_expr` or `having_expr` closure cannot be an assigned value yet: `ExpressionBuilder` is created only for those two closures (`crates/kiseri/src/query_builder/mod.rs:107`), and `set` has no closure form, so "should update one row using an expression" is not ported (`crates/kiseri/tests/update.rs:9`). The `sql` helpers (`sql::ref_`, `sql::val`) stand in for `eb.ref` and `eb.val` as the assigned value.

Rejected: one `where_` over an `IntoFilter` trait (tuples read poorly and compile errors confuse; D35); a macro for the callback form now (a design of its own).

## Open decisions

None. A new question goes here with its options before it is decided.
