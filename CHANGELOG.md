# Changelog

All notable changes to this project will be documented in this file. One changelog covers every crate, which share one version; an entry names its crate when it is not obvious (`sqlite:`, `cli:`).

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `kiseri-macros` (procedural macros, re-exported by `kiseri`) and `kiseri-libsql` (remote Turso Cloud driver). Names reserved, no API yet.
- `kiseri`: `Kiseri`, the entry point, and the select, insert, update, and delete builders (`select_from`, `insert_into`, `update_table`, `delete_from`), with `where_`, joins, `group_by`, `having`, `order_by`, `limit`, `offset`, and `returning`. Input errors surface from `compile()`, which returns a `CompiledQuery` with the SQL and its parameters.
- `kiseri`: `ExpressionBuilder` (`where_expr`, `having_expr`) and the `sql` helpers (`raw`, `id`, `ref_`, `table`, `lit`, `val`, `join`). `sql::raw` takes a string literal or text wrapped in `AssertSqlSafe`, so a dynamic string cannot reach the SQL unmarked.
- `kiseri`: the SQLite and Postgres compilers, with compile-only dialects (`SqliteDialect::compile_only()`, `PostgresDialect::compile_only()`). Values bind as parameters, identifiers are quoted, `in ()` with an empty list compiles to `1 = 0`, and `= None` compiles to `is null`. No driver yet, so queries are built and compiled but not run.
- `kiseri`: the `Value` and `Error` types, and the operation-node tree with `OperationNodeTransformer` and `OperationNodeVisitor` for rewriting or inspecting a query.

### Changed

- `kiseri`: `RawNode` fields are private, with `sql_fragments()` and `parameters()` readers. `RawNode::new` and the new `Op::custom` take a string literal or `AssertSqlSafe` text, so a dynamic `String` cannot reach the SQL through a custom operator.

## [0.0.0] - 2026-12-11

Reserves the crate names on crates.io and the `kiseri` formula in the Homebrew tap. No API yet.

### Added

- The workspace: `kiseri`, `kiseri-sqlite`, `kiseri-turso`, `kiseri-postgres`, and `kiseri-cli`, which builds the `kiseri` binary. No API yet.

[Unreleased]: https://github.com/riipandi/kiseri/compare/v0.0.0...HEAD
[0.0.0]: https://github.com/riipandi/kiseri/releases/tag/v0.0.0
