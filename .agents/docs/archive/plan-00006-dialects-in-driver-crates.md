---
status: done
created: 2026-12-14T18:41:34+07:00
updated: 2026-12-14T19:25:48+07:00
phases:
    - id: 1
      title: Core API a dialect outside the core needs
      status: done
      note: NoDriver public (Debug, Clone, Default); migration::DEFAULT_MIGRATION_TABLE replaces the private MIGRATION_TABLE and the migrator's own constant; introspection::query public with AssertSqlSafe<&'static str>, so the catalog and lock statements became literals (concat! macros per variant, same text). just verify 702 nextest + 49 doc tests, snapshots unchanged
    - id: 2
      title: Move the SQLite dialect into kiseri-sqlite
      status: done
      note: git mv of the four files plus mod.rs to kiseri-sqlite/src/dialect/; driver feature (default) gates rusqlite, futures-core, and every driver module; kiseri-sqlite has no rusqlite with default-features off. Core unit tests that used SQLite moved to crates/kiseri/tests/ (query_builder.rs, query_compiler.rs, ddl_compiler.rs, kiseri_instance.rs, migrator_compile_only.rs) with a path-only dev-dependency; rustdoc, CLI, 11 examples, README updated. K68 and D65 added, D7 superseded. The SQLite introspector unit test moved with its file
    - id: 3
      title: Move the Postgres dialect into kiseri-postgres
      status: done
      note: git mv of the four files plus mod.rs to kiseri-postgres/src/dialect/, advisory lock with the adapter; the driver feature gates tokio-postgres, deadpool-postgres, tokio, futures-core (value features use the weak tokio-postgres?/ form). The test files that compiled both dialects needed only import changes, since phase 2 had moved them to crates/kiseri/tests/. Citations moved by phases 1 and 2 re-pointed in this commit. K68 and D65 extended
    - id: 4
      title: Core tests without built-in dialects
      status: done
      note: no separate commit, phases 2 (SQLite, 9b108ce) and 3 (Postgres, f837ed2) carried it; dialect/ holds only the traits, and no core #[cfg(test)] names a dialect. Counts, `cargo test -p kiseri --all-features`, main at 7c38389 then this branch - core unit 177 then 82; core integration 227 then 321 (+94 moved from unit, query_builder 36, query_compiler 37, ddl_compiler 12, kiseri_instance 7, migrator_compile_only 2); core doc tests 13 then 13; the 1 unit test left over (find_autoincrement) moved with the SQLite introspector to kiseri-sqlite. Workspace nextest 702 and doc tests 49, equal before and after. No test lost
    - id: 5
      title: Callers, examples, and READMEs
      status: done
      note: CLI, examples, and driver tests were updated with phases 2 and 3; this commit finishes the root and crate READMEs, the changelog (Added and Changed), and records phase 4. P5 grep clean outside archive, docsite, and plans; the 11 examples print the same output
    - id: 6
      title: Docsite sync
      status: done
      note: nine guide pages re-imported from kiseri_sqlite and kiseri_postgres; drivers.md has a "Compile-only use without the driver" section (driver default feature, default-features = false, run snippet); installation.md crates and features tables, introduction, query-builder, roadmap, comparison, cancellation reworded. All 59 Rust blocks of the changed pages type-checked in a scratch crate with path deps (only blocks that continue an earlier snippet lack their own context), the new snippet ran; just docsite-build and rumdl check docsite pass; the P5 grep over docsite is empty
    - id: 7
      title: Agent docs sync, ledger close, handover
      status: done
      note: architecture.md target shape, D65, K68, D7 superseded, live file:line citations re-pointed (phases 1 to 3 did the rest); index rows and counts (K68, D65); handover-00005 written as partial (phase 8 pending) and handover-00004 archived as older; the plan is not archived until phase 8; research/kysely.md maps no kiseri paths, so unchanged
    - id: 8
      title: Final validation
      status: done
      note: "2026-12-14 at 17a5010, matrix green. just verify 702 nextest and 49 doc tests, equal to main at 7c38389 (the merge base; the matrix row's 4608a1e has the same counts). just test-sqlite 123, just test-pg 247 in each of three runs, just hack green. cargo tree with no default features: no rusqlite; no tokio-postgres, deadpool, or tokio (also with json, uuid, jiff). cargo doc -D warnings clean; the reference grep empty outside archive/. The 11 examples match main's output except a millisecond timing. just docsite-build and rumdl green. Publish dry run on a copy at 0.9.0: seven crates package and verify, no example crate, no dev-dependency cycle (0.0.0 on crates.io blocks the in-place dry run). The CLI live run on SQLite matches main. The closing commit also moves the dialect names in CHANGELOG [Unreleased] to the driver crates and renumbers the handover to 00005."
---

# Move each dialect into its driver crate, so the core knows no database

## Objective

The owner wants `kiseri` database-agnostic: the core holds the query tree, builders, compiler hooks, executor, and migrator, and each database lives in its own crate (`use kiseri_sqlite::{SqliteDialect, SqliteDriver};`). Today the SQLite and Postgres compilers, adapters, introspectors, and dialects sit in `crates/kiseri/src/dialect/` (D7). This plan moves them into `kiseri-sqlite` and `kiseri-postgres`, makes public the few core items a dialect outside the core needs (which a third-party MySQL crate would need anyway), and updates every caller, test, example, and page, so no `kiseri::dialect::sqlite` or `kiseri::dialect::postgres` path is left outside the archived ledger.

## Current state (verified in the tree, 2026-12-14, `main` at `4608a1e`)

- **The dialects are core modules.** `crates/kiseri/src/dialect/sqlite/` (`sqlite_dialect.rs`, `sqlite_query_compiler.rs`, `sqlite_adapter.rs`, `sqlite_introspector.rs`) and `dialect/postgres/` (the same four), 701 lines with `dialect.rs` and `dialect_adapter.rs`; `dialect/mod.rs:10-14` declares `pub mod postgres; pub mod sqlite;` and re-exports `Dialect`, `DialectAdapter`.
- **The traits are already public.** `Dialect`, `DialectAdapter`, `QueryCompiler`, `DefaultQueryCompiler`, `DatabaseIntrospector`, `Driver` are `pub`; a dialect outside the core can implement them.
- **Three crate-private items stand in the way.** `driver::NoDriver` is `pub(crate)` (`driver/no_driver.rs:8`), used by both `compile_only()`; `introspection::query` is `pub(crate)` (`introspection/mod.rs:147`), the bound-value runner for introspector catalog queries and the Postgres lock statements; `introspection::MIGRATION_TABLE` is `pub(crate)` (`introspection/mod.rs:18`), the name both introspectors hide. Nothing else in `dialect/sqlite/` or `dialect/postgres/` reaches a private item (`grep -h "crate::"` over those files).
- **References across the repository: 306 lines in 48 files**, from `git grep -cE 'dialect::sqlite|dialect::postgres|SqliteDialect|PostgresDialect|Sqlite(QueryCompiler|Adapter|Introspector)|Postgres(QueryCompiler|Adapter|Introspector)|dialect/sqlite|dialect/postgres'`:
  - core: 27 files in `crates/kiseri/src` (16 outside `dialect/`: rustdoc examples in the builders, `kiseri.rs`, `transaction.rs`, `expression_builder.rs`, `schema/*`; unit tests in `query_builder/tests.rs`, `query_compiler/tests.rs`, `query_compiler/ddl_tests.rs`, `kiseri.rs`, `migration/migrator.rs`), 3 in `crates/kiseri/tests` (`common/mod.rs` compiles every SQL snapshot for both dialects with `compile_only()`);
  - drivers: `kiseri-sqlite` (`src/lib.rs`, `src/driver.rs`, 7 test files), `kiseri-postgres` (`src/lib.rs`, `src/driver.rs`, 4 test files);
  - CLI: `crates/kiseri-cli/src/context.rs`, `session.rs`, `tests/common/mod.rs`;
  - examples: all 11 `examples/sqlite-*/src/main.rs`;
  - human docs: `README.md`, `CHANGELOG.md`, the READMEs of `kiseri`, `kiseri-sqlite`, `kiseri-postgres`, and nine docsite pages (`cancellation`, `drivers`, `errors`, `logging`, `migrations`, `query-builder`, `running-queries`, `schema`, `transactions`);
  - agent docs: `architecture.md`, `rust.md`, `shape.md`, live `issues/issue-00001-…`; and five archived ledger files (historical records, not rewritten).
- **Kysely ships every dialect in `kysely`** (`research/kysely.md`, D7). Moving them is a new difference.
- **`kiseri-turso` and `kiseri-libsql` are empty.** They will need the SQLite compiler; today they would take it from the core.

## Decisions

- **P1 (2026-12-14): the dialect lives with its driver; the core keeps only traits and the default compiler.** `kiseri-sqlite` exports `SqliteDialect`, `SqliteQueryCompiler`, `SqliteAdapter`, `SqliteIntrospector` at its root beside `SqliteDriver` (files under `src/dialect/`); `kiseri-postgres` the same four Postgres types. `kiseri::dialect` keeps `Dialect` and `DialectAdapter`. No alias stays in the core (no backward compatibility). Supersedes D7. Rejected: re-exporting the core types from the driver crates (the core still names two databases); a `kiseri-sqlite-core` crate per dialect (D7 rejected it, and P2 makes it unnecessary).
- **P2 (2026-12-14): the driver is a default Cargo feature of its crate.** Without it, `kiseri-sqlite` is the dialect alone and does not build `rusqlite`; `kiseri-postgres` without it does not build `tokio-postgres` or `deadpool`. A compile-only user writes `default-features = false`; `kiseri-turso` and `kiseri-libsql` will take the SQLite compiler the same way. The feature name is Q1. Rejected: no gate (every compile-only user and every SQLite-family driver builds the C library).
- **P3 (2026-12-14): the core makes public what an outside dialect needs, nothing more.** `kiseri::driver::NoDriver` (a driver that fails every query with `Error::NoDriver`, for `compile_only()`); `kiseri::migration::DEFAULT_MIGRATION_TABLE` (`"kiseri_migration"`, the name an introspector hides); and the bound-value runner for a dialect's own fixed statements, in the shape Q2 picks. Each gets rustdoc ending `Since v0.1.0.`.
- **P4 (2026-12-14): the SQL snapshot tests stay in the core, side by side per dialect.** `crates/kiseri/tests/` keeps comparing both dialects in one file, as Kysely's `testSql` does; `kiseri` takes `kiseri-sqlite` and `kiseri-postgres` as **path-only** dev-dependencies with `default-features = false` (no `version`, so `cargo publish` strips them and the cycle never reaches the registry). Core unit tests (`#[cfg(test)]` in `src/`) cannot use them, because a dev-dependency cycle links a second copy of `kiseri` into unit tests: a unit test that checks dialect SQL moves to `crates/kiseri/tests/`; one that needs only some dialect uses a private test dialect on `DefaultQueryCompiler`. Rustdoc examples in the core may use the dialect crates, since doc tests link the normal library. Rejected: splitting each snapshot file into one file per dialect crate (loses the side-by-side check that caught most compiler differences so far).
- **P5 (2026-12-14): nothing outside `.agents/docs/archive/` names the old paths.** The gate is `git grep -nE 'kiseri::dialect::(sqlite|postgres)|crates/kiseri/src/dialect/(sqlite|postgres)|dialect/(sqlite|postgres)/' -- ':!.agents/docs/archive'` returning nothing, plus `cargo doc` with `-D warnings` (no broken intra-doc link). Archived plans, issues, and handovers are records of their time and keep their paths.
- **Kysely difference.** Kysely ships every dialect in `kysely`; kiseri ships each in its driver crate, with the driver behind a default feature. One K-row lands with phase 2; D7 is marked superseded by the new D entry in the same commit.

## Owner picks (decided 2026-12-14)

- **Q1: the feature is `driver`, default on, in both crates.** `default-features = false` gives the dialect alone; `kiseri-turso` and `kiseri-libsql` will use `kiseri-sqlite` that way. Rejected: the library's name (`rusqlite`, `tokio-postgres`; a different name per crate).
- **Q2: the existing helper becomes `pub async fn kiseri::introspection::query(db: &QueryCreator, sql: AssertSqlSafe<&'static str>, parameters: Vec<Value>) -> Result<Vec<Row>>`.** Text reaches it only through `AssertSqlSafe` and a `'static` string, the seal every raw path uses. Rejected: an executable raw builder (`sql::raw(…).execute(&db)`; new builder API larger than this move needs, left for the plugin and raw-SQL work of Phase 4).

## Shape and enforcement points

| What | Where | The record |
| --- | --- | --- |
| Dialects live with drivers | `architecture.md`, a new D entry superseding D7; a K-row | the crate layout, the feature, the dev-dependency rule |
| The three core items | rustdoc of each; `architecture.md` in the same D entry | why each is public |
| Layout | `shape.md` crate rows and the `dialect/` module row; `crates/AGENTS.md` | where a dialect lives, how a new one is added |
| Users' imports | the READMEs, `docsite/docs/guide/*`, `examples/*`, `CHANGELOG.md` | `use kiseri_sqlite::{SqliteDialect, SqliteDriver};` |

## Execution rules

- **Atomic commit per phase**, each with the message its heading names, pushed to this plan's draft pull request (branch `refactor/dialects-in-driver-crates`); the go-ahead names the phases.
- **Phases 2 to 5 keep the tree building**: each phase compiles and passes `just verify` on its own; no phase leaves a broken import for a later one.
- **No behavior change.** Every SQL snapshot, driver test, CLI test, and example output stays identical; a diff in emitted SQL is a defect of the move.
- **No new dependency.** Only feature gates and path dev-dependencies change.
- **`Since v0.1.0.`** on every new public item; moved items keep theirs.

## Phases

1. **Core API a dialect outside the core needs.** P3 with Q2: `NoDriver` public, `DEFAULT_MIGRATION_TABLE`, the statement runner; the in-core dialects switch to them. Validation: `just verify`; the snapshot tests unchanged. _Commit: `refactor(core): expose what a dialect outside the core needs`._
2. **Move the SQLite dialect into kiseri-sqlite.** `git mv` the four files to `crates/kiseri-sqlite/src/dialect/`, the default feature (`driver`, Q1) around `rusqlite` and the driver, root re-exports, the core module removed; the core's snapshot tests and rustdoc switch to `kiseri_sqlite` through path-only dev-dependencies (P4); every other caller of the SQLite types updated in the same commit so the tree builds; the K-row and the D entry. Validation: `just verify`, `just test-sqlite`; `cargo build -p kiseri-sqlite --no-default-features` builds without `rusqlite` (`cargo tree -p kiseri-sqlite --no-default-features` shows no `rusqlite`). _Commit: `refactor(sqlite): move the SQLite dialect into kiseri-sqlite`._
3. **Move the Postgres dialect into kiseri-postgres.** The same for the four Postgres files, the advisory lock moving with the adapter. Validation: `just verify`, `just test-pg`; `cargo tree -p kiseri-postgres --no-default-features` shows no `tokio-postgres`. _Commit: `refactor(postgres): move the Postgres dialect into kiseri-postgres`._
4. **Core tests without built-in dialects.** P4 for unit tests: dialect-specific unit tests move to `crates/kiseri/tests/`, the rest use a private test dialect; `crates/kiseri/src/dialect/` holds only the traits. Validation: test counts before and after listed in the phase note (no test lost); `just verify`. _Commit: `test(core): check dialect SQL from the integration tests`._ (Phases 2 and 3 may already carry part of this to stay green; the note says which.)
5. **Callers, examples, and READMEs.** `kiseri-cli` imports and its feature wiring (`postgres` and `sqlite` enable the driver feature), the 11 `examples/sqlite-*`, the root and crate READMEs (the root README doc test runs), `CHANGELOG.md` `[Unreleased]` (a "Changed" entry for the import path). Validation: every example runs with `cargo run -p example-sqlite-<topic>` and prints the same output as before; `just test-sqlite`, `just test-pg` (the CLI suites); P5's grep returns nothing for these paths. _Commit: `refactor: import the dialects from their driver crates`._
6. **Docsite sync.** The nine guide pages and any other page or `docsite/theme/` text naming the old paths; `drivers.md` explains the default feature and compile-only use; `comparison.md` notes the per-crate dialects. Every changed snippet compiled or run. Validation: `just docsite-build`, `rumdl check`, P5's grep over `docsite/`. _Commit: `docs: import the dialects from their driver crates`._
7. **Agent docs sync, ledger close, handover.** `architecture.md` (the new D entry, D7 superseded, every live `file:line` citation that pointed into `dialect/sqlite|postgres` re-pointed, the K-row), `shape.md`, `rust.md`, `crates/AGENTS.md`, live issue-00001's paths, index rows, handover-00005. Validation: P5's full grep returns nothing outside `archive/`; `rumdl check .agents/docs`. _Commit: `docs: record the dialects in their driver crates and close plan-00006`._
8. **Final validation.** The matrix below. _Commit: none if green._

## Test matrix

| What | How | Green |
| --- | --- | --- |
| Full workspace | `just verify` | 0 warnings; test count equal to `main` at `4608a1e` (plus any new test) |
| SQLite and Postgres | `just test-sqlite`, `just test-pg` | all pass, CLI suites included |
| Features | `just hack` | every feature alone, `driver` off included |
| Dialect alone | `cargo tree -p kiseri-sqlite --no-default-features`, `cargo tree -p kiseri-postgres --no-default-features` | no `rusqlite`, no `tokio-postgres`, no `deadpool` |
| Publish | `cargo publish --workspace --dry-run` | the seven crates package and verify; the dev-dependency cycle does not appear |
| References | P5's grep; `cargo doc --workspace --no-deps` with `-D warnings` | nothing outside `archive/`; no broken link |
| Examples | `cargo run -p example-sqlite-<topic>` for all 11 | same output as before the move |
| Docsite | `just docsite-build`, `rumdl check` | builds, no lint |
| E2E | the CLI live run of plan-00004 (`init`, `migration:run`, `sql`) under `/tmp` on SQLite | same output |

## Explicitly out of scope

- The plugin system (roadmap Phase 4); it is core-level and does not depend on where dialects live.
- The Turso and libSQL drivers; they will use `kiseri-sqlite` without its default feature.
- Plan-00005 (conformance suite); it runs after this move, against the new import paths.
