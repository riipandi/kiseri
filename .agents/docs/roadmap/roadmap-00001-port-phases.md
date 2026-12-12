---
status: living
created: 2026-12-11T20:00:00+07:00
updated: 2026-12-12T23:25:55+07:00
references: research/kysely.md, research/laravel-rust-migrations.md, research/sqlx.md, architecture.md
---

# Roadmap: porting Kysely

> Phases of the port, in order. Each phase becomes a plan in `plans/` before any code; a plan runs only on the owner's go-ahead.

## Status

| ID | Entry | Status | Where | Updated |
| --- | --- | --- | --- | --- |
| Phase 0 | AST and compiler | landed (plan-00001, 3c9873b) | `archive/plan-00001-ast-and-compiler.md` | 2026-12-12 |
| Phase 1 | Execution | landed (plan-00002, branch feat/query-execution) | `archive/plan-00002-query-execution.md` | 2026-12-12 |
| Phase 2 | Schema and migrations | next | — | 2026-12-12 |
| Phase 3 | CLI | waiting on Phase 2 | — | 2026-12-11 |
| Phase 4 | Surface parity | parked | — | 2026-12-11 |
| Phase 5 | Typed layer | parked (unlock: Phase 1 ships and the untyped API settles) | — | 2026-12-11 |

## Phase 0: AST and compiler (no I/O)

- status: landed (plan-00001, 3c9873b) · updated 2026-12-12

`Node` enums for the select, insert, update, and delete trees; the `Transformer` and `Visitor` traits (from `operation-node/operation-node-transformer.ts`); the `QueryCompiler` trait and `DefaultQueryCompiler` with overridable hooks; `CompiledQuery { sql, parameters }`; the untyped select, insert, update, and delete builders with `where_`, joins, `order_by`, `limit`, and `returning`; the SQLite and Postgres compilers, all in `kiseri`. Tests compare explicit SQL and parameters per dialect, ported from Kysely's `test/node/src/`.

**First move:** the `Value` enum, the reference and table nodes, and `select_from(..).select(..)` compiling for both dialects.

## Phase 1: execution

- status: landed (plan-00002, branch feat/query-execution) · updated 2026-12-12

The `Dialect`, `Driver`, `Connection`, and `Adapter` traits; `QueryResult`; the rusqlite driver (dedicated thread, one connection, runtime-neutral channels) and the tokio-postgres driver (deadpool pool); query cancellation with Kysely's strategies on both; `execute`, `execute_take_first`, `execute_take_first_or_throw`; `Row` and `#[derive(FromRow)]` (which brings `kiseri-macros` online); `stream` as `futures_core::Stream`; RAII transactions and savepoints. The Turso and libSQL drivers wait until SQLite and Postgres are done.

## Phase 2: schema and migrations

- status: next · updated 2026-12-12

Schema builders (`create_table`, `alter_table`, `create_index`, `drop_*`), both introspectors, the `Migrator` (`kiseri_migration` table, batches, per-migration transactions, SHA-256 checksums, Postgres advisory lock), and two providers: single-file SQL migrations with `-- +kiseri Up`/`Down` markers, and Rust migrations embedded by `kiseri::migrations!`. Callable from the user's application and from the CLI, with hooks around each migration (D33).

## Phase 3: CLI

- status: waiting on Phase 2

The command set in `architecture.md` D12, `kiseri.toml` (D30) with per-app discovery for monorepos (D32), the destructive-command guard (D31), and `completions`; `kiseri-cli` also ships as a library whose clap commands, `Context`, and `execute` users embed in their own CLI (D33). The binary runs SQL migrations itself; for Rust migrations it delegates to the user's binary that calls `kiseri_cli::run`. Distribution (Homebrew tap, cargo-binstall archives, crates.io) is already wired in `release.yml`.

## Phase 4: surface parity

- status: parked

The join callback form (`inner_join` and friends taking a closure over a `JoinBuilder` with `on`, `on_ref`, `on_expr`; name to settle with the owner), CTEs, set operations, `on_conflict`, `case`, `fn` and window functions, JSON helpers, the plugins (WithSchema, HandleEmptyInLists, ParseJSONResults, DeduplicateJoins, CamelCase), then `merge_into`.

## Phase 5: typed layer

- status: parked (unlock: Phase 1 ships and the untyped API settles)

`#[derive(Table)]` typed columns and expressions producing the same nodes, then `kiseri codegen` from the introspector.
