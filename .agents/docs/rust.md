# Rust

updated: 2026-12-12T22:05:46+07:00

Contracts and traps of the Rust code. Decisions behind them: `architecture.md`.

## Dependency direction

- `kiseri` depends on no database driver and on one kiseri crate: `kiseri-macros`, optionally, behind its `derive` feature. `kiseri-macros` depends on no kiseri crate. Driver crates (`kiseri-sqlite`, `kiseri-postgres`, `kiseri-turso`, `kiseri-libsql`) depend on `kiseri`. `kiseri-cli` may depend on all of them.
- Runtime: `kiseri`, `kiseri-sqlite`, `kiseri-turso`, and `kiseri-macros` never depend on an async runtime (no `tokio::spawn`, no tokio types in public signatures). Only `kiseri-postgres` and `kiseri-cli` use tokio.
- Every compiler, adapter, and introspector lives in `kiseri`, as in Kysely (`dialect/sqlite/`, `dialect/postgres/` hold both compiler and driver there; kiseri splits off only the driver). Shared SQL goes into the default compiler, and a dialect overrides a hook. A driver crate never depends on another driver crate.

## Rust code

- Every member inherits `[workspace.package]` and sets `[lints] workspace = true`. Lints: `missing_docs` (warn, an error under `-D warnings`), `unreachable_pub`, `private_interfaces`, and `unsafe_code` denied.
- Dependencies are declared once in `[workspace.dependencies]` with the full `"x.y.z"` and only the features used; a member writes `name.workspace = true`.
- No `.unwrap()` / `.expect()` outside tests unless the panic is a true invariant, marked `// INVARIANT: …`.
- Builders take `self` by value and return a new builder, as Kysely's immutable builders do. A builder never executes on drop and never returns a `Result`: input errors surface from `compile()`.
- The query tree has one struct per node kind (`operation_node/`, each `Clone`), and an enum only where a position accepts several kinds: `RootNode` (`crates/kiseri/src/operation_node/root_node.rs:9`) and `ExpressionNode` (`crates/kiseri/src/operation_node/expression_node.rs:13`). A new node kind is a struct plus one method each on `OperationNodeTransformer` and `OperationNodeVisitor`, plus a variant of the enum that holds it; never a `kind` string.
- A builder parses its input in the method that takes it and stores the first error in its `error` field (`query_builder::keep`, `crates/kiseri/src/query_builder/mod.rs:47`); `compile()` returns that error before anything else (`QueryContext::compile`, `crates/kiseri/src/query_builder/mod.rs:38`), then the compiler's shape checks run. A builder method never returns a `Result`, and a second error does not replace the first.
- A node keeps what the caller wrote; a rewrite happens in the compiler's output, so a transformer sees the original tree. The empty `in ()` and `= None` rewrites (`D18`) are in the printer's `binary_operation` (`crates/kiseri/src/query_compiler/default_query_compiler.rs:536`), not in a parser.
- Async traits that the CLI needs behind `dyn` (dialect, driver, connection) stay object-safe: boxed futures, no generic methods.
- Running a query is acquire, execute, release (`QueryContext::execute`, `crates/kiseri/src/query_builder/mod.rs`); the release runs after a failed query too. Core has no timer, so the wait for a busy single connection belongs to `Driver::acquire_connection`, which returns `Error::ConnectionBusy` after the driver's own timeout (`crates/kiseri/src/driver/mod.rs`). A connection dropped without `release_connection` (a cancelled query drops its future) must free itself, so a driver ties availability to the connection value.
- `Error` is `Clone` but not `PartialEq`: tests match on a variant (`matches!` with a guard), never `assert_eq!` on an error or on a `Result` that holds one. A driver builds `Row::new(columns, values)` with one shared `Arc<[String]>` per result, and `QueryResult` fields are plain public ones, so a driver crate builds it with a struct literal.

## SQL safety

- A value always becomes a bound parameter; only `sql`-style raw helpers put caller text into SQL, and their names and docs say so.
- An identifier always passes through the dialect's quoting and escaping (`"` doubled for both SQLite and Postgres).
- The compiler emits SQL text and a parameter list together; a test asserts both.
- `sql::raw` takes `impl IntoRawSql`, implemented for `&'static str` and `AssertSqlSafe<T>` only (`crates/kiseri/src/raw_builder/sql.rs:42`); a `compile_fail` doc test proves a `String` is rejected (`crates/kiseri/src/raw_builder/sql.rs:66`). Keep that test when the helpers change, and give any new helper that inlines caller text the same gate. `RawNode` fields are private; `RawNode::new` and `Op::custom` take `impl IntoRawSql`, with `compile_fail` doc tests (`crates/kiseri/src/operation_node/raw_node.rs:12`, `crates/kiseri/src/operation_node/operator_node.rs:56`).

## Tests

- Compiler and builder tests are SQL snapshots: the builder call, then the expected SQL and parameters for each dialect. Port Kysely's own test cases where they exist (`kysely/test/node/src/`), with names from the sample-data rule.
- Kysely-derived cases live in `crates/kiseri/tests/`, one file per Kysely test file (`select.rs`, `where.rs`, `join.rs`, …). `tests/common/mod.rs` has `test_sql` (one builder, both dialects: SQL and parameters), `test_sql_postgres`, `test_sql_sqlite`, and `test_error` (which takes a predicate on the error). Each file's module doc opens with a line `ported N / skipped M of K` (K is Kysely's `testSql(` count for that file) and lists every skipped case with the feature it waits for; add a case and move the numbers in the same change. Where a kiseri rule differs from Kysely, the test asserts kiseri's output and the module doc names the difference.
- Unit tests of a module sit in its `tests` submodule or inline `#[cfg(test)]`; a public item's rustdoc example is a doc test, and the README example is the same code as the one on `Kiseri` (`crates/kiseri/src/kiseri.rs`).
- Postgres integration tests are `#[ignore]` by default and run with `--include-ignored` when `DATABASE_URL` is set (`just test-pg`, CI's Postgres job). SQLite tests use an in-memory database or a file under a temp dir.
- An async test waits for the final state it asserts.

## Traps

- Postgres binds by the server's parameter type: `tokio-postgres` binds a Rust `i64` to `int8` only, so `kiseri-postgres` has its own `ToSql for Value` (`crates/kiseri-postgres/src/bind.rs`) that matches the `Type` the server reports (`I64` to `int2`, `int4`, `int8`, `oid` with a range check; `F64` to `float4`, `float8`, `numeric`; `Text` to every text type and enums), refuses a pairing that would lose data, and accepts every `Type` in `accepts` so the refusal names the pairing. A `numeric` parameter goes out in text format through `encode_format`, and a `numeric` result decodes to its exact decimal as `Value::Text`.
- A Postgres portal lives only inside a transaction: `stream_query` opens one, reads `chunk_size` rows with `query_portal_raw`, commits at the end (a write with `returning` must keep its changes), and rolls back when the stream is dropped. A pooled connection returns to the pool when its value drops, so a cancelled query frees it. The driver prepares each statement without deadpool's statement cache, which grows without bound for builder-made SQL and breaks on a changed column type; a cache with a bound is a later change.
- `tokio-postgres` exposes the changed-row count but not the command tag, so `num_affected_rows` comes from the root node (insert, update, delete) and from raw SQL that returns no columns; Kysely reads the tag.
- Clippy runs with `-D warnings`, so an undocumented `pub` item fails the gate; document it rather than allow the lint.
- `rusqlite` is synchronous; never call it on the async executor. The SQLite driver owns its connection on a dedicated thread and takes commands over a channel (SQLx's model, `research/sqlx.md`). Kysely's SQLite adapter reports one connection, serialized by a mutex; keep that model for SQLite and Turso. The worker uses runtime-neutral channels (std, `futures-core`-compatible), never tokio.
- SQLite worker thread (`crates/kiseri-sqlite/src/`):
  - Availability is tied to the connection value (`SqliteConnection::drop` frees the gate), not to `release_connection`, because a cancelled query drops its future. A future dropped mid-query leaves its command on the worker, which runs it to the end; the next caller queues behind it until cancellation interrupts it.
  - The acquire timeout needs no runtime: `Acquire::poll` checks the clock, and the first time it must wait it starts one `std::thread` that sleeps on a condition variable until the deadline and wakes the waiter. Dropping the future cancels the thread. An uncontended acquire starts none.
  - The row channel is bounded in chunks (`STREAM_BUFFER_CHUNKS`); the worker blocks in `send` when it is full, and a dropped stream drops the receiver, which wakes and stops the worker. Do not make it unbounded.
  - `kiseri`'s `Value` has no `#[non_exhaustive]`, so a crate that enables `kiseri/json` (or `uuid`, `jiff`) through another dependency adds variants to every match in the driver. `worker::to_sql` ends in a wildcard arm that returns an error for a variant the driver's own feature did not forward; keep it.
  - A statement with no result columns is a write: `changes` and `last_insert_rowid` become `num_affected_rows` and `insert_id`, as Kysely's `SqliteDriver` does for a non-reader, so for DDL and `pragma` they are stale values. `insert … returning` has columns, so it returns rows and no counts.
  - `rusqlite` reports a syntax error while preparing as `SqlInputError`, not `SqliteFailure`; `error::map_error` handles both. SQLite rejects `offset` without `limit`. `prepare` rejects a second statement (`MultipleStatement`), so stacked statements cannot ride along in one query.
  - Tests poll with a parked-thread `block_on` (`tests/common/mod.rs`), not tokio; the feature round-trips in `tests/values.rs` and the bind tests in `worker.rs` run only with the crate's features on (`just test` has `--all-features`; run `cargo test -p kiseri-sqlite --all-features` for them).
- `turso` stays at an exact version with `default-features = false`: its default build fails on Rust 1.100 and installs a `mimalloc` global allocator into the user's binary.
- The binary `kiseri` and the library `kiseri` share a name, so the bin target sets `doc = false`; otherwise `cargo doc` writes both to `target/doc/kiseri/` and fails at random.
- A path dependency between workspace crates needs a `version` before `cargo publish`; `[workspace.dependencies]` carries both.
