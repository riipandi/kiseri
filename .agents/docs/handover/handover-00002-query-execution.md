---
status: done
created: 2026-12-12T23:17:30+07:00
plan: plan-00002-query-execution
---

# Handover: SQLite and Postgres run queries, docs synced, final validation done

## What this session did

Ran plan-00002 (roadmap Phase 1) on `feat/query-execution`: `kiseri` now runs queries. `SqliteDialect::new(SqliteDriver::open(..))` and `PostgresDialect::new(PostgresDriver::connect(..))` execute the four builders (`execute`, `execute_take_first`, `execute_take_first_or_throw`, the `_as` variants, `execute_result`), decode rows into `Row` or a `#[derive(FromRow)]` struct, run transactions with savepoints, stream rows, cancel in-flight queries, and log each query through `tracing`. All eleven phases are done and the plan is archived. Nothing is pushed.

Decisions are in `architecture.md`: D38 (raw SQL sealed), D39 (driver plugs into the dialect, the driver owns the acquire timeout), D40 (execute methods), D41 (`Error`), D42 (rows), D43 (`Value` variants and storage), D44 (`FromRow` derive), D45 (SQLite worker), D46 (Postgres driver), D47 (transactions), D48 (cancellation), D49 (`set_expr`). D6, D21, D23, D36, and D37 were corrected where the build made them stale, and D22 now says savepoint commands do log. The contracts and traps are in `rust.md` and `crates/AGENTS.md`; the layout is in `shape.md`.

Ledger moves: `issue-00001` item 1 is `resolved` (`3bbb94f`); roadmap Phase 1 is `landed (plan-00002, branch feat/query-execution)` and Phase 2 is `next`; the plan is `done` and archived (`archive/plan-00002-query-execution.md`); `handover-00001-query-tree-and-compiler.md` moved to `archive/`; `index.md` has the rows.

Docs: the root `README.md` Example is a program that runs against an in-memory SQLite database and is a doc test of `kiseri-sqlite` (`crates/kiseri-sqlite/src/lib.rs` includes the README under `#[cfg(doctest)]`, with `tokio` as a dev-dependency for its `#[tokio::main]`). The docsite has a new page, `guide/logging.md`, for the `tracing` feature; its snippet ran in a scratch crate on in-memory SQLite. The `kiseri-postgres` README, crate doc, and decode error no longer tell users to cast a column in the query, which the builder cannot do.

## Commits (this slice)

- `3bbb94f` phase 1, `fix(core): require AssertSqlSafe for custom operators and raw nodes`.
- `3173fc7` phase 2, `feat(core): add the driver contracts, rows, and execute methods`.
- `4378c39` phase 3, `feat(core): add JSON, UUID, and date values behind features`.
- `b167fe1` `ci: run tests and clippy with every feature enabled`.
- `b1f6d22` phase 4, `feat(macros): derive FromRow`.
- `636c525` phase 5, `feat(sqlite): run queries on a dedicated rusqlite thread`.
- `f2a10bf` phase 6, `feat(postgres): run queries on tokio-postgres with a deadpool pool`.
- `7cb3067` phase 7, `feat(core): add transactions, streams, and query cancellation`.
- `ee185f0` phase 8, `feat(core): log queries through tracing`.
- `4c00769` phase 9, `docs: document running queries, transactions, and drivers`.
- `cdcb3c7` phase 10, `docs: record the execution design` (adds this file).
- `b3f3782` `fix: harden query execution after the final audit`: `PostgresError` text omits the server's `DETAIL`, `acquire_timeout(Duration::MAX)` no longer panics, a SQLite bind failure names no value.
- Phase 11, `docs: close the query execution plan` (ledger only).

## What stayed open / the trap

Open threads:

1. Final validation ran (phase 11): the test matrix is green, `rust-verify-harden` and `security-review` found no medium or higher defect, and the low leftovers are in `issues/issue-00002-execution-audit-leftovers.md` (four items `considering`, with triggers).
2. The pull request for `feat/query-execution` (release target v0.1.0); no agent pushed anything. Cutting v0.1.0 is the owner's call. `cargo package -p kiseri-sqlite` alone fails while crates.io holds only the placeholder `kiseri 0.0.0` (no `jiff` feature); `cargo package --workspace`, which the release workflow runs, resolves the workspace crates against each other and passes.
3. Six decisions wait for the owner, listed under "Open decisions" in `architecture.md`: `transaction_with` (settings for the closure form), `connect_with` for Postgres, a public `SqliteError`, `IntoOperand` for the `uuid` and `jiff` types, `Display` for `QueryId`, and whether a dropped stream emits a `cancelled` event.
4. `issue-00001` items 2 and 3 (unary minus before a negative immediate, text immediates) stay `considering` with their triggers.
5. A dev-dependency on `tokio` in `kiseri-sqlite` runs the README doc test. The dependency list in `rules.md` says tokio is for `kiseri-postgres` and `kiseri-cli` only; the plan allowed it for tests, but the owner may prefer a different mechanism.

Follow-ups, not in this plan: a bounded statement cache for Postgres; TLS in `PostgresDriver::connect` (needs a TLS crate); Turso and libSQL drivers; selecting an expression (an aliased expression in `select`), which would let a user cast an unsupported Postgres column; roadmap Phase 2 (schema builders and the migrator) is next.

The traps:

- Citations drift. Phases 5 to 8 moved lines in `executor.rs`, `driver/mod.rs`, and `query_builder/mod.rs`, and `rust.md` and `issue-00001` pointed at old lines until the phase 10 sweep. Re-check a cited `file:line` when a phase touches the file.
- A claim in a phase note can be wrong by the next phase. "No event for transaction commands" was true for `begin`, `commit`, and `rollback` only; a savepoint command goes through `QueryContext::execute` and logs. Test the claim in a scratch crate before writing it down.
- Postgres cancellation through the `tokio-postgres` cancel token is racy (a stale cancel hit the next query about once in twenty runs). The control-connection call is the fix; do not simplify it back to the token (D48).
