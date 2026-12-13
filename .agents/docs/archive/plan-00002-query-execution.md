---
status: done
created: 2026-12-12T18:31:01+07:00
updated: 2026-12-12T23:25:55+07:00
phases:
    - id: 1
      title: Seal raw SQL behind IntoRawSql
      status: done
      note: closes issue-00001 item 1
    - id: 2
      title: Execution contracts, errors, rows, and results
      status: done
      note: the connection-wait timeout lives in the driver contract, not in core (no timer without a runtime)
    - id: 3
      title: Value variants for JSON, UUID, and dates
      status: done
      note: FromValue also parses Text (JSON, dates), and Text or 16 Bytes (UUID); storage encoding is for the drivers
    - id: 4
      title: FromRow derive in kiseri-macros
      status: done
      note: attribute namespace `kiseri`; tuple structs unsupported; json goes through a hidden `kiseri::__private::serde_json`
    - id: 5
      title: SQLite driver
      status: done
      note: acquire timeout via a lazily started std timer thread; no storage-class hints from decltype (FromValue already parses text and blobs); SqliteError stays crate-private
    - id: 6
      title: Postgres driver
      status: done
      note: statements prepared without deadpool's unbounded cache; pool wait timeout maps to ConnectionBusy, create or recycle timeouts to Driver; num_affected_rows from the root node (raw SQL counts only when it returns no columns); numeric binds in text format and decodes to Value::Text; recorded in D46
    - id: 7
      title: Transactions, connections, streams, and cancellation
      status: done
      note: begin/commit/rollback, abort_query, before_query, and transaction_ended are on DatabaseConnection (not Driver), savepoints compile in core; callback returns Result<T, E: From<Error>>; stream(chunk_size) takes the size as an argument; a query dropped in a transaction aborts it; CancelQuery on Postgres runs pg_cancel_backend on a control connection (a cancel token only for a pool of one); recorded in D47 and D48
    - id: 8
      title: Query logging through tracing
      status: done
      note: one event per execute and per stream end on target kiseri::query (DEBUG ok, ERROR failed), no event for begin, commit, rollback, or acquire failures (a savepoint command runs as a query and logs); Kiseri::log_parameters(bool) is the one setter; recorded in D22
    - id: 9
      title: Docsite sync
      status: done
      note: docsite guides for running queries, transactions, drivers, errors, cancellation; every snippet run against SQLite and Postgres; the tracing page (logging) added in phase 10
    - id: 10
      title: Agent docs sync, ledger close, handover
      status: done
      note: D38 to D49 record P1 to P12 as built, six open decisions listed in architecture.md; the README example is a doc test of kiseri-sqlite (a doc test in kiseri would need a driver dependency); handover-00002
    - id: 11
      title: Final validation
      status: done
      note: the matrix is green (339 tests in verify, 106 Kysely parity, SQLite and Postgres suites, doc tests, pnpm build, rumdl) and three timing re-runs passed; the audit fixed three low findings in b3f3782 and filed four leftovers in issue-00002; kiseri-sqlite packages together with kiseri and kiseri-macros (alone it cannot resolve the unpublished kiseri 0.0.0 features)
---

# Run queries: SQLite and Postgres drivers, rows, transactions, streams, and cancellation

## Objective

Roadmap Phase 1 (`roadmap/roadmap-00001-port-phases.md`): the builders from plan-00001 compile; after this plan they run. `Kiseri::new(SqliteDialect::new(SqliteDriver::open("hogwarts.db")?))` and `Kiseri::new(PostgresDialect::new(PostgresDriver::connect(url).await?))` execute queries, decode rows into `Row` or a `#[derive(FromRow)]` struct, run transactions with savepoints, stream rows, and cancel in-flight queries. The plan stops before schema builders and the migrator (Phase 2), Turso and libSQL drivers (deferred, D2), and the Phase 4 surface.

## Current state (verified in the tree, 2026-12-12)

- **Compile-only core.** `Dialect` has `create_query_compiler` and `create_adapter` only (`crates/kiseri/src/dialect/dialect.rs`); `QueryContext` holds the compiler and an unused adapter (`crates/kiseri/src/query_builder/mod.rs`, `#[allow(dead_code)]` on `adapter`).
- **`Error` is `Clone + PartialEq + Eq`** with compile variants only (`crates/kiseri/src/error.rs`); builders clone the stored error in `compile(&self)`.
- **`Value` has six variants** (`crates/kiseri/src/value.rs`); D4 feature variants are not built.
- **Driver crates are scaffolds**: `kiseri-sqlite`, `kiseri-postgres`, `kiseri-macros` hold only a crate doc (`crates/*/src/lib.rs`).
- **Open security item**: `Op::Custom(RawNode)` with public `RawNode.sql_fragments` lets a `String` reach SQL without `AssertSqlSafe` (`.agents/docs/issues/issue-00001-raw-sql-reachable-without-assert.md`, item 1); the owner chose to seal `RawNode` (2026-12-12).
- **No expression as a `set` value**: `ExpressionBuilder` exists only inside `where_expr` and `having_expr` closures (handover-00001, open threads).
- **Decisions this plan implements**: D2 (drivers, runtime), D4, D5, D6, D19 (`futures_core::Stream`), D20 (cancellation in full on SQLite and Postgres), D21 (`Error` and `DatabaseError`), D22 (`tracing`), D23 (`Row`, `FromRow`); research: `research/rust-drivers.md` (rusqlite 0.44 `ToSql` change, `i64` binds only to `INT8`, portals need a transaction, turso and libSQL deferred).
- **Approved dependencies** (`rules.md`, "Dependencies"): `tokio-postgres`, `deadpool-postgres`, `rusqlite`, `tokio` (Postgres and CLI only), `futures-core`, `jiff`, `uuid`, `serde_json`, `tracing`, `syn` 3, `quote`, `proc-macro2`. Not approved: any TLS crate.

## Decisions

Proposed 2026-12-12; the owner's approval of this plan settles them.

- **P1: `RawNode` is sealed.** Its fields become private with read accessors for plugins; `RawNode::new(impl IntoRawSql, parameters)` and `Op::custom(impl IntoRawSql)` are the only public constructors, so dynamic text needs `AssertSqlSafe` on every public path. Rejected: a separate sealed `CustomOp` (leaves `RawNode` constructible by plugins with any `String`); documenting the gap as Kysely does (weakens D15).
- **P2: drivers plug into the core dialects.** `SqliteDialect` and `PostgresDialect` stay in `kiseri` (D7) and gain `::new(impl Driver)`; `kiseri_sqlite::SqliteDriver::open(path)` / `::in_memory()` and `kiseri_postgres::PostgresDriver::connect(url)` / `::from_pool(deadpool_postgres::Pool)` build the drivers. `compile_only()` stays and its driver returns `Error::NoDriver` on execute, where Kysely's `DummyDriver` silently returns no rows. Rejected: dialect types inside the driver crates (duplicates the compiler wiring per driver, against D7).
- **P3: Kysely's execute names, plus typed variants.** Every builder gets `execute() -> Vec<Row>`, `execute_take_first() -> Option<Row>`, `execute_take_first_or_throw() -> Row` (`Error::NoResult`), and `execute_as::<T: FromRow>()`, `execute_take_first_as`, `execute_take_first_or_throw_as`. Write builders also get `execute_result()` returning Kysely's `InsertResult { insert_id, num_inserted_or_updated_rows }`, `UpdateResult { num_updated_rows }`, `DeleteResult { num_deleted_rows }`, because in Rust a call cannot return rows or a summary depending on whether `returning` was called. Rejected: type-state builders that change type on `returning` (doubles every write builder); one `execute()` returning a combined struct (unlike Kysely for selects).
- **P4: `Error` stays `Clone`; `PartialEq` goes.** New variants: `Database(Arc<dyn DatabaseError>)`, `NoResult`, `NoDriver`, `ConnectionBusy`, `TransactionAborted`, `TransactionCommitted`, `Cancelled`, `ColumnNotFound { column }`, `Decode { column, message }`, `Driver(Arc<dyn std::error::Error + Send + Sync>)` for I/O and pool errors. `Arc` keeps `compile(&self)` cloning the stored error cheaply. `DatabaseError` exposes `message`, `code` (SQLSTATE or SQLite extended code), `constraint`, `table`, `kind()` (`UniqueViolation`, `ForeignKeyViolation`, `NotNullViolation`, `CheckViolation`, `Other`) and `as_any` for downcasting. Tests move from `assert_eq!` on errors to `matches!`. Rejected: `Box` (loses `Clone`); a separate `CompileError` type (two error types for one `?`).
- **P5: rows decode per column.** `Row` holds column names and `Vec<Value>`; `row.get::<T>(index | "name")` goes through a `FromValue` trait implemented for the Rust types `Value` maps; `FromRow` is a core trait with a blanket impl for `Row`. Integer decoding checks range (`i32` from `I64` fails with `Decode` naming the column).
- **P6: `Value` gains `Json(serde_json::Value)` behind `json`, `Uuid(uuid::Uuid)` behind `uuid`, and `Date`, `Time`, `DateTime`, `Timestamp` (jiff `civil::Date`, `civil::Time`, `civil::DateTime`, `Timestamp`) behind `jiff`.** SQLite stores JSON as text, UUID as a 16-byte blob, dates as ISO 8601 text, and timestamps as RFC 3339 text in UTC; Postgres binds the native types. No feature is on by default. Rejected: `Zoned` (Postgres stores no zone; a timestamp is the lossless form).
- **P7: `#[derive(FromRow)]` takes `rename`, `rename_all`, `default`, `flatten`, `try_from`, and `json`,** SQLx's attribute set (`research/sqlx.md`), in `kiseri-macros` on `syn` 3, re-exported by `kiseri` behind `derive`. Errors point at the field span.
- **P8: the SQLite driver is a hand-rolled worker** (`research/rust-drivers.md`): one `std::thread` owns the `rusqlite::Connection`, takes boxed commands over `std::sync::mpsc`, replies through a small waker-based oneshot written in the crate (about 60 lines with tests), and streams rows through a bounded channel. Callers wait for the single connection with a timeout (default 5 s, configurable) that returns `Error::ConnectionBusy` (D6). `rusqlite` with `bundled`. Rejected: `tokio-rusqlite` and `async-sqlite` (pinned to rusqlite 0.43, no streaming); asking for `futures-channel` (not approved, and a 60-line oneshot does not justify a dependency).
- **P9: the Postgres driver binds through its own `ToSql for Value`** that matches the parameter type the server reports, decodes results in binary by column type into `Value`, streams through a portal inside a transaction, and pools with `deadpool-postgres`. TLS is not in this plan: `PostgresDriver::connect` uses `NoTls`, and `from_pool` accepts a pool the user built with any TLS connector. Rejected: adding `tokio-postgres-rustls` now (not approved; a later plan can add a `tls` feature).
- **P10: transactions follow D6 with Rust 2024 async closures.** `db.transaction(async |trx: &mut Transaction| { … })` commits on `Ok` and rolls back on `Err`; `db.start_transaction()` returns a `ControlledTransaction` with `commit`, `rollback`, `savepoint(name)`, `rollback_to_savepoint(name)`, `release_savepoint(name)`, names quoted as identifiers; `db.connection(async |conn| …)` pins one connection. `set_isolation_level` and `set_access_mode` mirror Kysely and are ignored on SQLite as Kysely does. The guard queues a rollback when dropped uncommitted.
- **P11: cancellation is a strategy on the dialect, overridable per query.** `CancelStrategy { IgnoreQuery, CancelQuery, KillSession }` (Kysely's `inflightQueryAbortStrategy`), default `CancelQuery`. Dropping an execute or stream future triggers it: Postgres runs `pg_cancel_backend` or `pg_terminate_backend` on a control connection; SQLite calls `InterruptHandle::interrupt`. `.cancel_strategy(..)` on a builder overrides it.
- **P12: `set_expr(column, |eb| …)` makes an expression a `set` value,** following the `where_expr` pair (D37). Rejected: a public `ExpressionBuilder` constructor (a second way to build expressions outside builders).
- **P13: items this plan adds end their rustdoc with `Since v0.1.0.`** v0.1.0 is unreleased and will ship Phase 0 and Phase 1 together.

## Shape and enforcement points

| What | Where | The record |
| --- | --- | --- |
| P1 to P12 | `architecture.md`, new D38 onward | each pick with its rejected alternatives |
| Driver contracts and traps | `rust.md`, `crates/AGENTS.md` | worker thread, binding by server type, portal needs a transaction, no tokio outside Postgres and CLI |
| Running queries, transactions, drivers | `docsite/docs/guide/`, homepage status tags, comparison column | the docsite sync rule (`AGENTS.md`, "Docsite sync") |
| User-visible change | `CHANGELOG.md` `[Unreleased]`, `README.md` example | the example executes against SQLite |
| Issue item | issue-00001 item 1 | `resolved` with the phase 1 commit |
| Roadmap | Phase 1 `taken (plan-00002)`, then `landed` | Phase 2 `next` |

## Execution rules

- **Atomic commit per phase**, message named per phase; the owner's go-ahead per phase (or a range) authorizes those commits only.
- **Branch**: `feat/query-execution` from `main`; one pull request after phase 11. Release target v0.1.0, not cut by this plan.
- **Dependencies**: only the approved list above. A TLS crate, `futures-channel`, or anything else stops the phase and asks.
- **Runtime**: `kiseri`, `kiseri-sqlite`, and `kiseri-macros` never depend on tokio (`rust.md`, "Dependency direction"); tests may use tokio as a dev-dependency.
- **Databases**: tests create and drop only their own objects (a schema or database named for the run); never touch an existing database (`rules.md`, "Secrets and test credentials").
- **Per-phase validation**: `just verify`, plus `just test-sqlite` for SQLite phases and `just test-pg` (Postgres from `compose.yaml`) for Postgres phases.
- **Executor**: phases go to `executor`, one brief per phase; phases 5 and 6 may run in parallel worktrees after phase 4.
- **Security**: phases 1, 5, and 6 run the `security-review` skill (value binding and raw SQL) before their commit.

## Phases

1. **Seal raw SQL behind `IntoRawSql`** (P1) — private `RawNode` fields with accessors, `RawNode::new`, `Op::custom`; the transformer and visitor and every constructor updated; the issue's probe becomes a compile-fail doc test. Validation: `just verify`; a compile-fail test that `Op::Custom(RawNode { … })` with a `String` does not compile; issue-00001 item 1 flips to `resolved`. _Commit: `fix(core): require AssertSqlSafe for custom operators and raw nodes`._
2. **Execution contracts, errors, rows, and results** — `Driver`, `DatabaseConnection` (object-safe, boxed futures, D5) with `execute_query` and `stream_query`, `QueryResult { rows, num_affected_rows, insert_id }`, `Dialect::create_driver`, the executor behind `QueryContext` (bracket acquire, release, single-connection mutex with timeout), `Error` per P4, `DatabaseError`, `Row`, `FromValue`, `FromRow`, `InsertResult`/`UpdateResult`/`DeleteResult`, the execute methods (P3), `set_expr` (P12), `NoDriver` for `compile_only()`. A test driver in `kiseri`'s tests returns canned rows. Validation: `just verify`; executor tests over the test driver for every execute method, `NoResult`, `NoDriver`, decode errors naming the column, and range-checked integers. _Commit: `feat(core): add the driver contracts, rows, and execute methods`._
3. **Value variants** (P6) — `json`, `uuid`, `jiff` features with `From`/`FromValue` impls. Validation: `just verify`; `cargo hack check -p kiseri --each-feature` (`just hack`); round-trip unit tests per variant. _Commit: `feat(core): add JSON, UUID, and date values behind features`._
4. **`#[derive(FromRow)]`** (P7) — `kiseri-macros` on `syn` 3, `kiseri` feature `derive`. Validation: `just verify`; tests for each attribute; compile-fail tests (`trybuild` is not approved, so doc tests with `compile_fail`) for an unknown attribute and a missing column type. _Commit: `feat(macros): derive FromRow`._
5. **SQLite driver** (P8) — `kiseri-sqlite`: worker, oneshot, `SqliteDriver::open`/`in_memory`, binding, decoding by declared and storage type, `last_insert_rowid`, `changes`, error mapping to `DatabaseError` kinds, row streaming. Validation: `just test-sqlite`: every builder executed against an in-memory database seeded with the wizard, house, and spell tables; a unique violation maps to `UniqueViolation`; a second caller times out with `ConnectionBusy`; a stream of 10 000 rows stays bounded. _Commit: `feat(sqlite): run queries on a dedicated rusqlite thread`._
6. **Postgres driver** (P9) — `kiseri-postgres`: `PostgresDriver::connect`/`from_pool`, `ToSql for Value` by server type, binary decoding by column type, SQLSTATE mapping, portal streaming. Validation: `just test-pg` against `compose.yaml` Postgres in a per-run schema: every builder, `int4` and `int8` parameters, every `Value` variant with features on, unique and foreign-key violations, streaming 10 000 rows with a bounded buffer. _Commit: `feat(postgres): run queries on tokio-postgres with a deadpool pool`._
7. **Transactions, connections, streams, cancellation** (P10, P11, D19) — `transaction`, `start_transaction` with savepoints, `connection`, `stream`/`stream_as`, `CancelStrategy`, rollback-on-drop, `TransactionAborted`/`TransactionCommitted`. Validation: `just test-sqlite` and `just test-pg`: commit and rollback, nested savepoints, a dropped uncommitted transaction rolled back before the next use, using the outer `db` inside a SQLite transaction returns `ConnectionBusy` instead of hanging, a dropped long query is cancelled on the server (`pg_sleep` interrupted; SQLite recursive CTE via `sql::raw` interrupted), streams through plugins per chunk. _Commit: `feat(core): add transactions, streams, and query cancellation`._
8. **Query logging** (D22) — `tracing` feature: one event per query with SQL, duration, rows; parameters only with `log_parameters(true)`. Validation: `just verify`; a test subscriber captures an event without parameters by default. _Commit: `feat(core): log queries through tracing`._
9. **Docsite sync** — guides for running queries, transactions and connections, drivers (SQLite, Postgres), errors; Query builder page and homepage tags move from "Compile-only" to the new state; comparison column for drivers, async, typed results; installation shows the driver crates. Every snippet runs against an in-memory SQLite database in a scratch crate before it lands. Validation: `pnpm build`; snippet run log; `rumdl check .`. _Commit: `docs: document running queries, transactions, and drivers`._
10. **Agent docs sync, ledger close, handover** — `architecture.md` D38 onward (P1 to P12), `rust.md`, `crates/AGENTS.md`, `shape.md`, README example executing against SQLite as a doc test, `CHANGELOG.md`, roadmap Phase 1 landed and Phase 2 next, issue-00001 item 1 resolved, `index.md`, handover. Validation: cited `file:line` resolve; `rumdl check .`; the README doc test runs. _Commit: `docs: record the execution design`._
11. **Final validation** — the matrix below; `rust-verify-harden` and `security-review` over `crates/`; the plan archived. Validation: all rows green. _Commit: `docs: close the query execution plan` (ledger only)._

## Test matrix

| What | How | Green |
| --- | --- | --- |
| Unit | `cargo nextest run --workspace` | executor over the test driver, values, decoding, derive |
| Features | `just hack` | every feature alone and together compiles and tests |
| SQLite | `just test-sqlite` | every builder, transactions, savepoints, streams, interrupt, busy timeout |
| Postgres | `just test-pg` with `compose.yaml` | every builder, typed binding, SQLSTATE mapping, portals, cancel and kill |
| Kysely parity | `cargo nextest run -p kiseri --test '*'` | the plan-00001 cases still green |
| SQL safety | `security-review`; compile-fail tests for raw SQL | no `String` reaches SQL without `AssertSqlSafe`; values always bound |
| Docs | `cargo test --workspace --doc`; docsite snippet runs; `pnpm build` | README and site examples execute |
| Lint | `just verify` | 0 warnings, `cargo deny` clean |
| CLI | — | n/a: the CLI is Phase 3 |
| E2E | — | n/a: no application surface |

## Explicitly out of scope

- **Schema builders, introspectors, the migrator, migration locks** — Phase 2.
- **Turso and libSQL drivers** — deferred until SQLite and Postgres are done (D2).
- **TLS for `PostgresDriver::connect`** — needs a TLS dependency the owner has not approved; `from_pool` accepts a TLS-enabled pool meanwhile.
- **Join callbacks, `set_many`, a `row!` macro, `walk_*` helpers, the `sql!` template, CTEs, functions, plugins beyond the trait** — Phase 4 or later (D37, handover-00001).
- **Cutting the v0.1.0 release** — the owner decides after this plan lands.
