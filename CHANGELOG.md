# Changelog

All notable changes to this project will be documented in this file. One changelog covers every crate, which share one version; an entry names its crate when it is not obvious (`sqlite:`, `cli:`).

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `kiseri-macros` (procedural macros, re-exported by `kiseri`) and `kiseri-libsql` (remote Turso Cloud driver). Names reserved, no API yet.
- `kiseri`: `Kiseri`, the entry point, and the select, insert, update, and delete builders (`select_from`, `insert_into`, `update_table`, `delete_from`), with `where_`, joins, `group_by`, `having`, `order_by`, `limit`, `offset`, and `returning`. Input errors surface from `compile()`, which returns a `CompiledQuery` with the SQL and its parameters.
- `kiseri`: `ExpressionBuilder` (`where_expr`, `having_expr`) and the `sql` helpers (`raw`, `id`, `ref_`, `table`, `lit`, `val`, `join`). `sql::raw` takes a string literal or text wrapped in `AssertSqlSafe`, so a dynamic string cannot reach the SQL unmarked.
- `kiseri`: the SQLite and Postgres compilers, with compile-only dialects (`SqliteDialect::compile_only()`, `PostgresDialect::compile_only()`). Values bind as parameters, identifiers are quoted, `in ()` with an empty list compiles to `1 = 0`, and `= None` compiles to `is null`.
- `kiseri`: the `Value` and `Error` types, and the operation-node tree with `OperationNodeTransformer` and `OperationNodeVisitor` for rewriting or inspecting a query.
- `kiseri`: the driver contracts (`Driver`, `DatabaseConnection`, `QueryResult`, in `kiseri::driver`, object-safe with boxed futures), `SqliteDialect::new(driver)` and `PostgresDialect::new(driver)`, and the execute methods on the four builders: `execute`, `execute_take_first`, `execute_take_first_or_throw`, their `_as` variants for any `FromRow` type, and `execute_result` on the write builders (`InsertResult`, `UpdateResult`, `DeleteResult`). A `compile_only()` dialect returns `Error::NoDriver` when a query runs.
- `kiseri`: `Row` with `get` by name or position, `FromValue` (integers are range-checked, and a decode error names the column), `FromRow`, and the `DatabaseError` trait with `DatabaseErrorKind`.
- `kiseri`: `Value::Json`, `Value::Uuid`, `Value::Date`, `Value::Time`, `Value::DateTime`, and `Value::Timestamp`, behind the `json` (`serde_json`), `uuid`, and `jiff` features, none on by default. Each has `From` and `FromValue`; the JSON and jiff types also decode from text and `Uuid` from text or 16 bytes, which is what SQLite returns.
- `kiseri`: `#[derive(FromRow)]` (the `derive` feature, from `kiseri-macros`) for structs with named fields: each field reads the column of the same name. The `#[kiseri(...)]` attributes are `rename_all` (`snake_case`, `lowercase`, `UPPERCASE`, `camelCase`, `PascalCase`, `SCREAMING_SNAKE_CASE`, `kebab-case`) on the struct, and `rename`, `default` (a missing column becomes `Default::default()`), `flatten`, `try_from = "Type"`, and `json` (needs the `json` feature) on a field. Errors point at the field.
- `kiseri`: `UpdateQueryBuilder::set_expr(column, |eb| ...)` assigns an expression built by the `ExpressionBuilder`.
- `sqlite`: `SqliteDriver` (`open`, `in_memory`, `acquire_timeout`) runs queries on `rusqlite` 0.44 (bundled SQLite) through one connection on a dedicated thread, with no async runtime. A second caller waits for the connection and gets `Error::ConnectionBusy` after the acquire timeout (5 seconds by default). Results carry the rows, `insert_id` (`last_insert_rowid`), and `num_affected_rows` (`changes`); constraint failures map to `DatabaseErrorKind` (unique and primary key, foreign key, not null, check). `stream_query` yields rows in chunks through a bounded buffer. The `json`, `uuid`, and `jiff` features forward to `kiseri` and bind JSON as text, UUID as a 16-byte blob, dates as ISO 8601 text, and timestamps as RFC 3339 text in UTC.
- `postgres`: `PostgresDriver::connect(url)` (a pooled, TLS-free connection through `deadpool-postgres`) and `PostgresDriver::from_pool(pool)` run kiseri queries on PostgreSQL. Parameters bind by the type the server reports (`i64` to `int2`, `int4`, `int8`; `f64` to `float4`, `float8`, `numeric`), rows decode in binary by column type, server errors map to `DatabaseErrorKind` by SQLSTATE (`PostgresError` gives the rest), and `stream_query` reads a portal inside a transaction. The `json`, `uuid`, and `jiff` features bind the matching `Value` variants as native types.
- `kiseri`: transactions. `Kiseri::transaction(async |trx| ...)` commits when the closure returns `Ok` and rolls back on `Err`; `Kiseri::start_transaction()` returns a builder (`set_isolation_level`, `set_access_mode`, `execute`) for a `ControlledTransaction` with `commit`, `rollback`, `savepoint`, `rollback_to_savepoint`, and `release_savepoint` (names are quoted as identifiers). Using a committed transaction returns `Error::TransactionCommitted`, and a rolled-back or aborted one `Error::TransactionAborted`. `Kiseri::connection(async |conn| ...)` pins one connection for the closure. Dropping a transaction that has not ended rolls it back before its connection is used again. On SQLite, using the outer `Kiseri` inside a transaction returns `Error::ConnectionBusy` after the acquire timeout, where Kysely hangs.
- `kiseri`: `stream(chunk_size)` and `stream_as::<T>(chunk_size)` on the four builders return a `futures_core::Stream` of rows, read `chunk_size` at a time.
- `kiseri`: query cancellation. `CancelStrategy` (`IgnoreQuery`, `CancelQuery`, `KillSession`) is set on the dialect (`SqliteDialect::cancel_strategy`, `PostgresDialect::cancel_strategy`, default `CancelQuery`) and per query with `.cancel_strategy(..)`; dropping an execute future or a stream mid-flight applies it. A query that the database cancelled, whoever asked, is `Error::Cancelled`. The driver contract gains `begin_transaction`, `commit_transaction`, `rollback_transaction`, `before_query`, `abort_query`, and `transaction_ended` on `DatabaseConnection`.
- `sqlite`: transactions, savepoints, and cancellation through `InterruptHandle::interrupt` (`KillSession` behaves like `CancelQuery`).
- `postgres`: transactions with the isolation level and access mode, savepoints, and cancellation: `CancelQuery` runs `pg_cancel_backend` and `KillSession` runs `pg_terminate_backend` on another pooled connection (`KillSession` also drops the connection from the pool); a pool of one falls back to a cancel request without TLS and closes the connection. `tokio` is now a dependency of `kiseri-postgres`.
- `kiseri`: the `tracing` feature (off by default) emits one event per executed query on the `kiseri::query` target, at `DEBUG` when it succeeds and `ERROR` when it fails, with the SQL, `duration_ms`, `rows`, `affected_rows`, `query_id`, and an `outcome` (`ok`, or the error kind). A stream emits one event when it ends. Parameters are included only after `Kiseri::log_parameters(true)`, and error messages never are, since a database can echo parameter values in them.

### Changed

- `kiseri`: `Error` is no longer `PartialEq` (a driver error has no equality); it stays `Clone`. Match on a variant instead. New variants cover running queries: `Database`, `NoResult`, `NoDriver`, `ConnectionBusy`, `TransactionAborted`, `TransactionCommitted`, `Cancelled`, `ColumnNotFound`, `Decode`, and `Driver`. `SqliteDialect` and `PostgresDialect` are no longer `Copy`.
- `kiseri`: `RawNode` fields are private, with `sql_fragments()` and `parameters()` readers. `RawNode::new` and the new `Op::custom` take a string literal or `AssertSqlSafe` text, so a dynamic `String` cannot reach the SQL through a custom operator.

## [0.0.0] - 2026-12-11

Reserves the crate names on crates.io and the `kiseri` formula in the Homebrew tap. No API yet.

### Added

- The workspace: `kiseri`, `kiseri-sqlite`, `kiseri-turso`, `kiseri-postgres`, and `kiseri-cli`, which builds the `kiseri` binary. No API yet.

[Unreleased]: https://github.com/riipandi/kiseri/compare/v0.0.0...HEAD
[0.0.0]: https://github.com/riipandi/kiseri/releases/tag/v0.0.0
