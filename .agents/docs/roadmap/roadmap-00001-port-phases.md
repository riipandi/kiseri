---
status: living
created: 2026-12-11T20:00:00+07:00
updated: 2026-12-11T20:00:00+07:00
references: research/kysely.md, research/laravel-rust-migrations.md, research/sqlx.md, architecture.md
---

# Roadmap: porting Kysely

> Phases of the port, in order. Each phase becomes a plan in `plans/` before any code; a plan runs only on the owner's go-ahead.

## Phase 0: AST and compiler (no I/O)

- status: next · updated 2026-12-11

`Node` enums for the select, insert, update, and delete trees; the `Transformer` and `Visitor` traits (from `operation-node/operation-node-transformer.ts`); the `QueryCompiler` trait and `DefaultQueryCompiler` with overridable hooks; `CompiledQuery { sql, parameters }`; the untyped select, insert, update, and delete builders with `where_`, joins, `order_by`, `limit`, and `returning`; the SQLite and Postgres compilers, all in `kiseri`. Tests are SQL snapshots per dialect, ported from Kysely's `test/node/src/`.

**First move:** the `Value` enum, the reference and table nodes, and `select_from(..).select(..)` compiling for both dialects.

## Phase 1: execution

- status: waiting on Phase 0

The `Dialect`, `Driver`, `Connection`, and `Adapter` traits; `QueryResult`; the rusqlite driver (dedicated thread, one connection, mutex), the turso driver, and the tokio-postgres driver (pool); `execute`, `execute_take_first`, `execute_take_first_or_throw`; row decoding; RAII transactions and savepoints.

## Phase 2: schema and migrations

- status: waiting on Phase 1 (and the open migration decisions 1 to 3 in `architecture.md`)

Schema builders (`create_table`, `alter_table`, `create_index`, `drop_*`), both introspectors, the `Migrator` with its lock (Postgres advisory lock, SQLite single connection), and two migration providers: SQL files (`.up.sql`/`.down.sql`) and Rust migrations embedded by a `kiseri::migrations!` directory macro.

## Phase 3: CLI

- status: waiting on Phase 2

`kiseri init`, `migration:create` and the rest of the `migration:` group, the `seed:` and `database:` groups, `sql` (verbs: `architecture.md`, open decision 7), and the config file. The binary runs SQL-file migrations itself; Rust migrations run through a `kiseri_cli::run` entry point in the user's binary. Distribution (Homebrew tap, cargo-binstall archives, crates.io) is already wired in `release.yml`.

## Phase 4: surface parity

- status: parked

CTEs, set operations, `on_conflict`, `case`, `fn` and window functions, JSON helpers, the plugins (WithSchema, HandleEmptyInLists, ParseJSONResults, DeduplicateJoins, CamelCase), `stream`, then `merge_into`.

## Phase 5: typed layer

- status: parked (unlock: Phase 1 ships and the untyped API settles)

`#[derive(Table)]` typed columns and expressions producing the same nodes, then `kiseri codegen` from the introspector.
