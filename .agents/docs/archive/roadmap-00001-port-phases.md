---
status: living
created: 2026-12-11T20:00:00+07:00
updated: 2026-12-18T09:49:07+07:00
references: research/kysely.md, research/laravel-rust-migrations.md, research/sqlx.md, architecture.md
---

# Roadmap: porting Kysely

> Phases of the port, in order. Each phase becomes a plan in `plans/` before any code; a plan runs only on the owner's go-ahead.
>
> **Closed 2026-12-18.** Phases 0 to 5 and RI-1 to RI-6 landed and shipped in v0.1.0 (tag `v0.1.0`, `dd2a84d`). The parked entries RI-7 to RI-10 moved, unchanged, to roadmap-00003; the Turso and libSQL drivers, which Phase 1 deferred, are DR-7 and DR-8 in roadmap-00002.

## Status

| ID | Entry | Status | Where | Updated |
| --- | --- | --- | --- | --- |
| Phase 0 | AST and compiler | landed (plan-00001, 3c9873b) | `archive/plan-00001-ast-and-compiler.md` | 2026-12-12 |
| Phase 1 | Execution | landed (plan-00002, cc04af3) | `archive/plan-00002-query-execution.md` | 2026-12-13 |
| Phase 2 | Schema and migrations | landed (plan-00003, 2d12635) | `archive/plan-00003-schema-and-migrations.md` | 2026-12-13 |
| Phase 3 | CLI | landed (plan-00004, 678eeec) | `archive/plan-00004-cli-commands.md` | 2026-12-14 |
| Phase 4 | Surface parity | landed (plan-00012, PR #41) | `archive/plan-00012-surface-parity.md` | 2026-12-16 |
| Phase 5 | Typed layer | landed (plan-00014, PR #50; ships in v0.1.0) | `archive/plan-00014-typed-layer.md` | 2026-12-16 |
| RI-1 | `transaction_with` | landed as `Kiseri::transaction()` returning a `TransactionBuilder` (plan-00012 phase 9) | `architecture.md` D47 | 2026-12-16 |
| RI-2 | A dropped stream emits `cancelled` | landed (plan-00013 phase 1) | `architecture.md` D22 | 2026-12-16 |
| RI-3 | `PostgresDriver::connect_with` | landed as `PostgresDriver::builder` (plan-00008, f361d8a) | `architecture.md` D67 | 2026-12-15 |
| RI-4 | Postgres TLS in `connect` | landed as the `tls` feature and `PostgresDriverBuilder::tls` (plan-00008, f361d8a); `connect` stays TLS-free | `architecture.md` D67 | 2026-12-15 |
| RI-5 | `Display` for `QueryId` | landed (plan-00012 phase 7) | `architecture.md` D22 | 2026-12-16 |
| RI-6 | Rust seeds | landed (plan-00013 phase 2) | `architecture.md` D71 | 2026-12-16 |
| RI-7 | Windows runner testing | moved to roadmap-00003 (2026-12-18) | `roadmap/roadmap-00003-after-first-release.md` | 2026-12-18 |
| RI-8 | Views, schemas, and custom types in the schema builders | moved to roadmap-00003 (2026-12-18) | `roadmap/roadmap-00003-after-first-release.md` | 2026-12-18 |
| RI-9 | TLS in the `kiseri` CLI | moved to roadmap-00003 (2026-12-18) | `roadmap/roadmap-00003-after-first-release.md` | 2026-12-18 |
| RI-10 | Postgres `numeric`, array, `interval`, and `inet` values | moved to roadmap-00003 (2026-12-18) | `roadmap/roadmap-00003-after-first-release.md` | 2026-12-18 |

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

- status: landed (plan-00012, PR #41; the differences from Kysely are K74 to K103 and D69) · updated 2026-12-16

Aliased expressions and subqueries as tables, join callbacks (`inner_join_on` and its siblings over a `JoinBuilder`), lateral joins, `update ... from`, `delete ... using`, functions, aggregates, window functions, `case`, set operations, CTEs, insert from a select, `on_conflict`, SQLite's insert actions, `distinct_on`, row locks, JSON paths and helpers, the plugins (`WithSchema`, `CamelCase`, `ParseJsonResults`, `DeduplicateJoins`; `HandleEmptyInLists` is skipped, K97), and `merge_into` on Postgres. RI-1 and RI-5 landed with it. Not built, by the owner's choice: `then_update` and `then_insert` with a builder, `modifyEnd`, `top`, `output` (K100), and the plugin options Kysely has beyond the four of `CamelCase` (K98, K99).

## Phase 5: typed layer

- status: landed (plan-00014, PR #50; the differences from Kysely are K105 to K109 and K111, and D72) · updated 2026-12-16

`#[derive(Table)]` typed column handles over the existing builders, producing the same nodes, with typed inserts and updates (`New<Name>`, `<Name>Patch`, `set_from`), and `kiseri schema:generate` from the introspector (owner picks T1 to T15 in plan-00014). Not built, by the owner's choice: a type-state builder that infers the result type, and handles for aliased tables (K108).

## Parked from Phase 1

Each entry was an open decision in `architecture.md`; the owner deferred it on 2026-12-12 and the tree keeps the behavior described.

### RI-1: `transaction_with`

- status: landed (plan-00012 phase 9, owner 2026-12-15) · updated 2026-12-16

`Kiseri::transaction()` returns a `TransactionBuilder` with `set_isolation_level`, `set_access_mode`, and `execute(callback)`, as Kysely's does (`crates/kiseri/src/transaction.rs`). The closure form `transaction(callback)` is gone. The callback keeps its commit-on-`Ok` and rollback-on-`Err` behavior. SQLite ignores both settings (D47).

### RI-2: A dropped stream emits `cancelled`

- status: landed (plan-00013 phase 1, owner 2026-12-15) · updated 2026-12-16

A stream dropped before its end emits one event with `outcome = "cancelled"`, at `DEBUG`, the rows read so far, and the time until the drop. `drive` owns a `StreamLog` guard (`crates/kiseri/src/query_log.rs`), whose `Drop` emits the event when the stream did not end or fail first (D22, K104).

### RI-3: `PostgresDriver::connect_with`

- status: landed (plan-00008, f361d8a: `PostgresDriver::builder` with `max_size`, `wait_timeout`, `connect_timeout`, `tls`, and `runtime`; `architecture.md` D67) · updated 2026-12-15

The builder replaced both `connect_with` and `from_pool`. `connect(url)` keeps its 5 s timeouts and the pool's default size.

### RI-4: Postgres TLS in `connect`

- status: landed (plan-00008, f361d8a: the `tls` feature and `PostgresDriverBuilder::tls(connector)`, a connector from a crate the user picks; `architecture.md` D67) · updated 2026-12-15

`connect` still builds the pool without TLS; the builder is the way to TLS. No TLS crate is bundled, so none needed approval.

### RI-5: `Display` for `QueryId`

- status: landed (plan-00012 phase 7, owner 2026-12-15) · updated 2026-12-16

`QueryId` implements `Display` (`crates/kiseri/src/query_id.rs`), the number, and the `tracing` event writes `query_id` through it (`crates/kiseri/src/query_log.rs`).

## Parked from Phase 3

The CLI's runner has been run on macOS and Linux only; each entry names what would reopen it.

### RI-6: Rust seeds

- status: landed (plan-00013 phase 2, owner 2026-12-15) · updated 2026-12-16

`kiseri::migration::Seed`, `kiseri::seeds!`, and `kiseri_cli::run(migrations, seeds)` mirror Rust migrations; `seed:run` and the `--seed` flags go to `[migrations] runner` when the seeds folder holds an `.rs` file (D71, K67). `seed:create --rust` writes a Rust seed.

### RI-7: Windows runner testing

- status: moved to roadmap-00003 (2026-12-18), unchanged · updated 2026-12-18

The runner that hands Rust migrations to the user's binary (`crates/kiseri-cli/src/runner.rs`) splits its command line without a shell and starts the program with `std::process::Command`. The tests have run on macOS and Linux only; Windows path and quoting rules are unchecked.

**Unlock:** a report from a Windows user, or the owner adding a Windows target to CI. **First move:** run `tests/rust_migrations.rs` on Windows and fix what fails, starting with `split` and the program lookup.

## Parked from the v0.1.0 scope

The owner left these three out of v0.1.0 on 2026-12-18 (plan-00016, picks R2, R4, and R5). The docsite roadmap page lists them under "Not scheduled yet", and `limitations.md` says what a user does meanwhile. None has a release target.

### RI-8: Views, schemas, and custom types in the schema builders

- status: moved to roadmap-00003 (2026-12-18), unchanged · updated 2026-12-18

The schema builders cover tables and indexes (`create_table`, `alter_table`, `create_index`, `drop_*`); `crates/kiseri/src/schema/` has no builder for a view, a schema, a type, or a comment. Kysely has them (`create_view`, `create_schema`, `create_type`), and K34 records the gap. The introspectors already read views. Until then a raw statement (`sql::raw(..).execute(&db)`, plan-00016 R3), a SQL migration file, or `kiseri sql` runs that DDL.

**Unlock:** the owner picks it; it grows the public builder API, so it goes through a plan. **First move:** read Kysely's `create-view-builder.ts`, `create-schema-builder.ts`, and `create-type-builder.ts` at the pinned commit and write down which options SQLite and Postgres can run.

### RI-9: TLS in the `kiseri` CLI

- status: moved to roadmap-00003 (2026-12-18), unchanged · updated 2026-12-18

The CLI connects to Postgres through `PostgresDriver::connect`, which builds its pool with `NoTls` (`crates/kiseri-postgres/src/pool.rs:137`), so a URL with `sslmode=require` fails. The library already takes a connector through the `tls` feature and `PostgresDriverBuilder::tls` (RI-4); the binary bundles none, and bundling one is a new dependency (`rules.md`, "Dependencies").

**Unlock:** the owner approves a TLS crate (`postgres-native-tls` or `tokio-postgres-rustls`, with the build and size cost of each). **First move:** compare the two against the CLI's release archives (Linux through zigbuild), then build the driver with `PostgresDriverBuilder::tls` from the URL's `sslmode`.

### RI-10: Postgres `numeric`, array, `interval`, and `inet` values

- status: moved to roadmap-00003 (2026-12-18), unchanged · updated 2026-12-18

`Value` has no decimal, array, interval, or network variant (`crates/kiseri/src/value.rs:12-47`). A `numeric` column reads as its exact decimal text (`crates/kiseri-postgres/src/decode.rs:68`); an array, `interval`, or `inet` column fails the row with `Error::Decode`. Text does not bind to a `numeric` column. A new `Value` variant touches every dialect, `FromRow`, and `schema:generate`.

**Unlock:** the owner picks it; it changes a public enum, so it goes through a plan, and a decimal type needs a crate choice (a new dependency). **First move:** list which Postgres types the conformance suite should round-trip, then decide between new `Value` variants and an opaque variant that keeps the text form.
