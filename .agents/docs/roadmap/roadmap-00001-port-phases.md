---
status: living
created: 2026-12-11T20:00:00+07:00
updated: 2026-12-15T16:00:00+07:00
references: research/kysely.md, research/laravel-rust-migrations.md, research/sqlx.md, architecture.md
---

# Roadmap: porting Kysely

> Phases of the port, in order. Each phase becomes a plan in `plans/` before any code; a plan runs only on the owner's go-ahead.

## Status

| ID | Entry | Status | Where | Updated |
| --- | --- | --- | --- | --- |
| Phase 0 | AST and compiler | landed (plan-00001, 3c9873b) | `archive/plan-00001-ast-and-compiler.md` | 2026-12-12 |
| Phase 1 | Execution | landed (plan-00002, cc04af3) | `archive/plan-00002-query-execution.md` | 2026-12-13 |
| Phase 2 | Schema and migrations | landed (plan-00003, 2d12635) | `archive/plan-00003-schema-and-migrations.md` | 2026-12-13 |
| Phase 3 | CLI | landed (plan-00004, 678eeec) | `archive/plan-00004-cli-commands.md` | 2026-12-14 |
| Phase 4 | Surface parity | in progress (plan-00012; phase 1 approved 2026-12-15) | `plans/plan-00012-surface-parity.md` | 2026-12-15 |
| Phase 5 | Typed layer | parked (unlock: Phase 1 ships and the untyped API settles) | — | 2026-12-11 |
| RI-1 | `transaction_with` | planned (plan-00012 phase 9: `transaction()` becomes a builder) | `architecture.md` D47 | 2026-12-12 |
| RI-2 | A dropped stream emits `cancelled` | parked (owner-deferred 2026-12-12) | `architecture.md` D22 | 2026-12-12 |
| RI-3 | `PostgresDriver::connect_with` | landed as `PostgresDriver::builder` (plan-00008, f361d8a) | `architecture.md` D67 | 2026-12-15 |
| RI-4 | Postgres TLS in `connect` | landed as the `tls` feature and `PostgresDriverBuilder::tls` (plan-00008, f361d8a); `connect` stays TLS-free | `architecture.md` D67 | 2026-12-15 |
| RI-5 | `Display` for `QueryId` | planned (plan-00012 phase 7) | `architecture.md` D22 | 2026-12-12 |
| RI-6 | Rust seeds | parked (owner-deferred 2026-12-14) | `architecture.md` D64 | 2026-12-14 |
| RI-7 | Windows runner testing | parked (unlock: a Windows user or a Windows CI target) | `architecture.md` D61 | 2026-12-14 |

## Phase 0: AST and compiler (no I/O)

- status: landed (plan-00001, 3c9873b) · updated 2026-12-12

`Node` enums for the select, insert, update, and delete trees; the `Transformer` and `Visitor` traits (from `operation-node/operation-node-transformer.ts`); the `QueryCompiler` trait and `DefaultQueryCompiler` with overridable hooks; `CompiledQuery { sql, parameters }`; the untyped select, insert, update, and delete builders with `and_where`, joins, `order_by`, `limit`, and `returning`; the SQLite and Postgres compilers, all in `kiseri`. Tests compare explicit SQL and parameters per dialect, ported from Kysely's `test/node/src/`.

**First move:** the `Value` enum, the reference and table nodes, and `select_from(..).select(..)` compiling for both dialects.

## Phase 1: execution

- status: landed (plan-00002, cc04af3) · updated 2026-12-13

The `Dialect`, `Driver`, `Connection`, and `Adapter` traits; `QueryResult`; the rusqlite driver (dedicated thread, one connection, runtime-neutral channels) and the tokio-postgres driver (deadpool pool); query cancellation with Kysely's strategies on both; `execute`, `execute_take_first`, `execute_take_first_or_throw`; `Row` and `#[derive(FromRow)]` (which brings `kiseri-macros` online); `stream` as `futures_core::Stream`; RAII transactions and savepoints. The Turso and libSQL drivers wait until SQLite and Postgres are done.

## Phase 2: schema and migrations

- status: landed (plan-00003, 2d12635) · updated 2026-12-13

Schema builders (`create_table`, `alter_table`, `create_index`, `drop_*`), both introspectors, the `Migrator` (`kiseri_migration` table, batches, per-migration transactions, SHA-256 checksums, Postgres advisory lock), and two providers: single-file SQL migrations with `-- +kiseri-up` and `-- +kiseri-down` markers, and Rust migrations embedded by `kiseri::migrations!`. Callable from the user's application and from the CLI, with hooks around each migration (D33).

## Phase 3: CLI

- status: landed (plan-00004, 678eeec) · updated 2026-12-14

The command set in `architecture.md` D12, `kiseri.toml` (D30) with per-app discovery for monorepos (D32), the destructive-command guard (D31), and `completions`; `kiseri-cli` also ships as a library whose clap commands, `Context`, and `execute` users embed in their own CLI (D33). The binary runs SQL migrations itself; for Rust migrations it delegates to the user's binary that calls `kiseri_cli::run`. Distribution (Homebrew tap, cargo-binstall archives, crates.io) is already wired in `release.yml`.

## Phase 4: surface parity

- status: in progress (plan-00012, phase 1 approved 2026-12-15) · updated 2026-12-15

The join callback form (`inner_join` and friends taking a closure over a `JoinBuilder` with `on`, `on_ref`, `on_expr`; name to settle with the owner), CTEs, set operations, `on_conflict`, `case`, `fn` and window functions, JSON helpers, the plugins (WithSchema, HandleEmptyInLists, ParseJSONResults, DeduplicateJoins, CamelCase), then `merge_into`.

## Phase 5: typed layer

- status: parked (unlock: Phase 1 ships and the untyped API settles)

`#[derive(Table)]` typed columns and expressions producing the same nodes, then `kiseri codegen` from the introspector.

## Parked from Phase 1

Each entry was an open decision in `architecture.md`; the owner deferred it on 2026-12-12 and the tree keeps the behavior described.

### RI-1: `transaction_with`

- status: planned (plan-00012 phase 9, owner 2026-12-15: `transaction()` returns a builder with `set_isolation_level`, `set_access_mode`, and `execute(callback)`) · updated 2026-12-15

`Kiseri::transaction` starts with the default settings (`crates/kiseri/src/transaction.rs:106`). Settings need `start_transaction().set_isolation_level(..).execute()` and an explicit `commit`. Kysely's `transaction()` returns a builder with `execute(callback)`.

**Unlock:** a request for settings on the closure form. **First move:** a builder in front of the closure, or a second method; settle the name with the owner.

### RI-2: A dropped stream emits `cancelled`

- status: parked (owner-deferred 2026-12-12; unlock: a `tracing` user needs to see abandoned streams) · updated 2026-12-12

A stream dropped before its end emits no event (`drive`, `crates/kiseri/src/executor.rs:391`). The cost of an event with `outcome = "cancelled"` is instrumentation in a `Drop` path.

**Unlock:** a request from a logging user. **First move:** emit from the stream's drop guard with the rows read so far.

### RI-3: `PostgresDriver::connect_with`

- status: landed (plan-00008, f361d8a: `PostgresDriver::builder` with `max_size`, `wait_timeout`, `connect_timeout`, `tls`, and `runtime`; `architecture.md` D67) · updated 2026-12-15

The builder replaced both `connect_with` and `from_pool`. `connect(url)` keeps its 5 s timeouts and the pool's default size.

### RI-4: Postgres TLS in `connect`

- status: landed (plan-00008, f361d8a: the `tls` feature and `PostgresDriverBuilder::tls(connector)`, a connector from a crate the user picks; `architecture.md` D67) · updated 2026-12-15

`connect` still builds the pool without TLS; the builder is the way to TLS. No TLS crate is bundled, so none needed approval.

### RI-5: `Display` for `QueryId`

- status: planned (plan-00012 phase 7, owner 2026-12-15) · updated 2026-12-15

`QueryId` has no `Display` (`crates/kiseri/src/query_id.rs:13`), so the `tracing` event writes the inner `u64` (`crates/kiseri/src/query_log.rs:73`).

**Unlock:** a request for the id in a log line or an error. **First move:** a `Display` that prints the number.

## Parked from Phase 3

The CLI ships SQL seeds only and has been run on macOS and Linux only; each entry names what would reopen it.

### RI-6: Rust seeds

- status: parked (owner-deferred 2026-12-14; unlock: a user needs seeds written in Rust) · updated 2026-12-14

`seed:run` reads `.sql` files and fails on an `.rs` file in the seeds folder (`crates/kiseri-cli/src/seed.rs`, `load`). A Rust seed needs what Rust migrations have: a compile-time embed and a user binary that carries it.

**Unlock:** a request for seeds in Rust. **First move:** a `seeds!` macro that mirrors `migrations!`, a `Seed` value, and `kiseri_cli::run` taking seeds beside migrations; the runner of `architecture.md` D61 then covers `seed:run`.

### RI-7: Windows runner testing

- status: parked (unlock: a Windows user or a Windows CI target) · updated 2026-12-14

The runner that hands Rust migrations to the user's binary (`crates/kiseri-cli/src/runner.rs`) splits its command line without a shell and starts the program with `std::process::Command`. The tests have run on macOS and Linux only; Windows path and quoting rules are unchecked.

**Unlock:** a report from a Windows user, or the owner adding a Windows target to CI. **First move:** run `tests/rust_migrations.rs` on Windows and fix what fails, starting with `split` and the program lookup.
