---
status: approved
created: 2026-12-21T09:30:00+07:00
updated: 2026-12-22T01:10:00+07:00
releases:
    - version: v0.6.0
      scope: kiseri-duckdb (DuckdbDialect and its driver), DuckDB in the conformance suite and CI, the CLI behind an opt-in feature
      phases: 1-10
phases:
    - id: 1
      title: Research and decision records
      status: done
    - id: 2
      title: Core refusals and hooks for DuckDB
      status: done
    - id: 3
      title: The kiseri-duckdb crate and DuckdbDialect
      status: done
    - id: 4
      title: The DuckDB driver
      status: done
    - id: 5
      title: Conformance and CI on DuckDB
      status: done
    - id: 6
      title: The CLI on DuckDB
      status: done
    - id: 7
      title: Packaging kiseri-duckdb
      status: done
    - id: 8
      title: Docsite and READMEs for DuckDB
      status: done
    - id: 9
      title: Agent docs sync and handover
      status: done
    - id: 10
      title: Final validation and release of v0.6.0
      status: pending
---

# Ship DuckDB in v0.6.0

## Objective

Kiseri runs on DuckDB (roadmap-00002 DR-2): a new crate `kiseri-duckdb` with `DuckdbDialect` (compiler, adapter, introspector) and `DuckdbDriver` on the official `duckdb` crate, the conformance suite on DuckDB in CI, and the `kiseri` command on DuckDB behind an opt-in feature. One release, v0.6.0, on `feat/duckdb-driver`. The boundary: no DuckDB 1.x, no async DuckDB crate, no Arrow API in Kiseri's public surface, no extensions beyond `json`, and no change to the migration table's schema or to any SQL the other dialects emit.

## Current state (verified in the tree, 2026-12-21, `main` at `77dd891`, v0.5.0)

- **No DuckDB code.** `crates/` holds `kiseri`, `kiseri-cli`, `kiseri-conformance`, `kiseri-libsql`, `kiseri-macros`, `kiseri-mysql`, `kiseri-postgres`, `kiseri-sqlite`, `kiseri-turso`. The docsite has a planned page (`docsite/docs/0.x/{en,id}/guide/drivers/official/duckdb.md`).
- **The default compiler is Postgres-shaped.** `DefaultQueryCompiler` writes `"` identifiers and `$n` placeholders (`crates/kiseri/src/query_compiler/default_query_compiler.rs:239-251`), the forms DuckDB reads (`research/duckdb-dialect.md`, section 1).
- **Refusals.** `Clause` already has the variants DuckDB needs to refuse for its MySQL-only and lock forms: `RowLock`, `ForShare`, `BetweenSymmetric`, `OnConstraint`, `ReplaceInto`, `InsertIgnore`, `OnDuplicateKeyUpdate`, `UpdateOrderByLimit`, `DeleteOrderByLimit`, `ModifyColumn`, `AddIndex`, `Unsigned`, `Deferrable`, `PartialIndex`, `MultiTableUpdate`, `MultiTableDelete` (`default_query_compiler.rs:22-170`). Missing: auto-increment, identity, stored generated columns, foreign-key actions, and a split of `InsertOrAction` (DuckDB runs `or replace` and `or ignore`, not `or abort`, `or fail`, `or rollback`).
- **JSON.** The JSON reference printer writes no parentheses (`default_query_compiler.rs:1699-1735`); DuckDB binds `->` looser than `=`, so `a -> 'k' = x` fails there.
- **Transactions.** The adapter has `supports_returning` and `supports_transactional_ddl` (`crates/kiseri/src/dialect/dialect_adapter.rs:17-22`) and no flag for savepoints or isolation levels; `savepoint_command` (`crates/kiseri/src/transaction.rs`) does not go through `check_clause`.
- **The SQLite driver** wraps synchronous rusqlite on a worker thread with `interrupt` cancellation (`crates/kiseri-sqlite/src/driver/`), the model this plan copies.
- **CLI.** `turso` and `libsql` are opt-in features (`crates/kiseri-cli/Cargo.toml:29`); URL schemes are parsed in `crates/kiseri-cli/src/url.rs:10-90` (`turso:<path>`, `turso://<path>`, `turso::memory:`).
- **Ledgers.** K-rows end at K157 and D-rows at D76 (`architecture.md`). `## Unreleased` is empty. The workspace is at 0.5.0 and the MSRV is 1.90.

Research: `research/duckdb.md` (the crate: `duckdb` 1.20001.0 bundles DuckDB 2.0.1, MIT, MSRV 1.88, a 3-minute cold bundled build and a 47 MB stripped binary, mandatory `arrow` 60; API, concurrency, errors, mapping onto the driver contract) and `research/duckdb-dialect.md` (probes on DuckDB 2.0.1 and 1.4.4: compiler differences, `alter table`, transactions, migrator, introspector, conformance, prior art).

## Owner picks (2026-12-21)

| ID | Question | Pick |
| --- | --- | --- |
| U1 | Crate | `duckdb` pinned at `=1.20001.0`, `default-features = false`, features `bundled` and `json`. Rejected: `duckdb-neo` (beta, unstable C API). |
| U2 | Supported engine | DuckDB 2.0.x only, the version the crate bundles (LTS to 2027-10-22). |
| U3 | CLI | A `duckdb` feature of `kiseri-cli`, off by default, as `turso` and `libsql`: the release archives and the GHCR image leave it out. |
| U4 | Connections | One connection on one worker thread per database, as `kiseri-sqlite`. No pool of clones. |
| U5 | Refusal wording (phase 4 review) | The savepoint and isolation refusals say "this database"; no public name method on `DialectAdapter`. |
| U6 | Builder methods (phase 4 review) | `DuckdbDriver::builder` keeps `read_only`, `threads`, `max_memory`, and `acquire_timeout`. |
| U7 | Conformance profile (phase 4 review) | DuckDB's `Profile` sets `json_as_text` and `uuid_as_text` to true, since those columns decode as text. |
| U8 | Abort and rollback (phase 6 review) | The driver no longer ends the transaction on a failed statement: `rollback()` works, `commit` returns `TransactionAborted`, later statements fail with DuckDB's own error (as Postgres). |
| U9 | `migration:fresh` (phase 6 review) | On DuckDB it drops tables in passes, then the sequences, so it can run repeatedly (K171). |
| U10 | `database:drop` (phase 6 review) | Removes the file and its `.wal` only; a `<file>.tmp` spill directory stays, and the docs say so (phase 8). |

## Open picks (accepted as recommended by the owner, 2026-12-21; recorded in `architecture.md`, D77)

| ID | Question | Recommendation |
| --- | --- | --- |
| P1 | Savepoints | `Transaction::savepoint` (and `rollback_to`, `release`) fail with `Error::UnsupportedClause` (a new `Clause::Savepoint`) before any SQL reaches DuckDB, through a new adapter flag `supports_savepoints` (default true). A parse error would abort the transaction on 2.0.1. |
| P2 | Isolation levels | A transaction that sets an isolation level fails the same way (`Clause::IsolationLevel`, adapter flag `supports_isolation_levels`); `read only` works. |
| P3 | Auto-increment | `auto_increment()`, `generated_always_as_identity()`, `generated_by_default_as_identity()`, and `stored()` refuse at `compile()` on DuckDB (new `Clause::AutoIncrement`, `Clause::Identity`, `Clause::StoredGeneratedColumn`). The docs show a key from `create sequence` and `default_to(sql::raw("nextval('wizard_id')"))`. No new builder method. |
| P4 | Foreign-key actions | `on_delete` and `on_update` with `cascade`, `set null`, or `set default` refuse at `compile()` (new `Clause::ForeignKeyAction`); `restrict` and `no action` pass. |
| P5 | `insert or ..` | `Clause::InsertOrAction` keeps meaning "any `or` action"; a new `Clause::InsertOrAbortFailRollback` covers the three DuckDB rejects, so SQLite stays unchanged and DuckDB refuses only those. The exact variant names are settled in Phase 2 against the K81 naming. |
| P6 | JSON references | A compiler hook `parenthesize_json_reference` (default false) that DuckDB turns on, writing `("doc" -> 'k')`. Other dialects' SQL does not change. |
| P7 | Multi-statement strings | The driver rejects a query string with more than one statement before running it (`duckdb-rs` runs them all), by scanning the text for a second statement (preparing runs every statement but the last, so a check after it is too late); a `security-review` closes Phase 4. |
| P8 | Error kinds | Unique, primary key, foreign key, not null, and check violations are read from DuckDB 2.0.1's message text; `code()` returns `None`. The mapping is pinned by tests on the exact strings. |
| P9 | The 2.0.1 abort | The driver tracks a failed statement inside a transaction and makes `commit` return `TransactionAborted`, since DuckDB's `commit` reports success while rolling back. |
| P10 | CLI URLs | `duckdb:<path>`, `duckdb://<path>`, `duckdb::memory:`, as `turso`; a relative path resolves against the config directory. |
| P11 | Values | `json`, `uuid`, and `jiff` features on `kiseri-duckdb`, as the other drivers; dates convert in the driver (the crate has no `jiff` feature). HUGEINT decodes within i64 range and fails outside it. Arrow stays internal. |
| P12 | Streaming | `stream` reads DuckDB's chunks lazily (`stream_arrow` under the hood), so a large result does not materialize (`research/duckdb.md`: 1.5 GB against 42 MB for 60M rows). |
| P13 | Extensions | `autoinstall_known_extensions` and `autoload_known_extensions` are off; only the bundled `core_functions` and `json` load (`icu` stays behind `bundled-icu`, off). No network at run time. |
| P14 | Third-party notices | DuckDB's bundled C++ third-party licenses ship as `crates/kiseri-duckdb/THIRD-PARTY-NOTICES` and in the crate's package, and `deny.toml`'s `chrono` advisory comment names `arrow` too. |

## Decisions

- **The compiler is the default one, refusing what DuckDB cannot run.** `research/duckdb-dialect.md` shows the Postgres forms run unchanged; DuckDB overrides only P3 to P6 and the existing refusals listed under Current state.
- **The adapter.** `supports_returning` true, `supports_transactional_ddl` true (probed on 2.0.1 and 1.4.4, against `kysely-duckdb`'s claim), `supports_savepoints` false, `supports_isolation_levels` false, and the default `MigrationLock::none()`: the one writer connection serializes migrations in a process, and DuckDB's file lock refuses a second process.
- **The introspector** reads `duckdb_columns()` with `duckdb_tables()` and `duckdb_views()` (the query is in `research/duckdb-dialect.md`, section 3), compares names case-insensitively, and reads a `nextval(..)` default as auto-incrementing with no default value.
- **The driver** runs every statement on its worker thread, cancels with the connection's `interrupt` handle, rejects a second statement (P7), tracks the abort (P9), maps errors (P8), and never opens one file twice in a process (one connection, U4). `insert_id` is `None`; `returning` is the way to read keys.
- **Kysely differences** get K-rows from K158 in the phase that lands them: each new refusal, the JSON parentheses, the sequence key, transactional DDL against the community dialects, savepoints and isolation refused, the abort, `insert_id` none, error kinds from messages, no migration lock, the introspector, and `on conflict` keeping the first of duplicate rows.
- **Emitted SQL.** SQLite, Postgres, MySQL, MariaDB, Turso, and libSQL output does not change; Phase 2 proves it with the existing snapshots.

## Execution rules

- One branch, `feat/duckdb-driver`, and one draft pull request. One commit per phase with the message below, pushed without asking once the owner approves the plan. Merging and tagging wait for the owner's word, through `ship`.
- New public items end their doc comment with `Since v0.6.0.`; a Kysely difference gets its K-row in the same commit.
- Docs land with the behavior, in both languages, through the `clarity` skill; `check-locales.mjs` passes after every docsite change.
- Gates per phase: `just verify`. `just test-sqlite`, `test-turso`, `test-libsql`, `test-pg`, `test-mysql`, `test-mariadb` for Phase 2 (core). `just test-duckdb` from Phase 5. A live CLI run for Phase 6. `security-review` for Phases 4 and 6. `just docsite-build` and `rumdl check .` for docs.
- Ask before: a public item beyond this plan, a dependency beyond U1, and any change to another dialect's SQL.
- Phase 4 is the riskiest (the C++ build, the abort, streaming). Its undo is to drop the driver module and keep the compile-only dialect of Phase 3.

## Phases

1. **Research and decision records.**
   - **Lands.** `research/duckdb.md` and `research/duckdb-dialect.md`; `rust-drivers.md` points at them. D77 records U1 to U4 and P1 to P14. roadmap-00002 DR-2 in progress for v0.6.0. This plan.
   - **Validation.** `rumdl check .`.
   - _Commit: `docs: record the DuckDB research and picks`._
2. **Core refusals and hooks for DuckDB** (P1 to P6).
   - **Lands.** The new `Clause` variants and their checks; the adapter flags `supports_savepoints` and `supports_isolation_levels` and the checks in `Transaction` before any SQL; the `parenthesize_json_reference` hook. Each one documented, with its K-row.
   - **Validation.** Snapshot tests for the new refusals on a compile-only test dialect; every existing snapshot unchanged; all six database suites pass.
   - _Commit: `feat(core): add refusals and hooks for DuckDB`._
3. **The `kiseri-duckdb` crate and `DuckdbDialect`.**
   - **Lands.** `crates/kiseri-duckdb` with `DuckdbDialect`, `DuckdbQueryCompiler`, `DuckdbAdapter`, and `DuckdbIntrospector`, and a `driver` feature on by default, as the other driver crates.
   - **Validation.** `cargo hack check -p kiseri-duckdb --each-feature`; snapshot tests (SQL text and parameters) for every builder form DuckDB runs or refuses.
   - _Commit: `feat(duckdb): add the DuckDB dialect`._
4. **The DuckDB driver.**
   - **Lands.** `DuckdbDriver` (`open(path)`, `open_in_memory()`, and `builder(path)` with the session config of P13), the worker thread, `interrupt` cancellation, chunked streaming (P12), transactions with `read only`, the abort (P9), the single-statement guard (P7), error mapping (P8), and value decoding (P11).
   - **Validation.** Unit tests, including the exact 2.0.1 error strings and a two-statement string refused. `security-review`.
   - **Undo.** Drop the driver module and keep Phase 3.
   - _Commit: `feat(duckdb): add the DuckDB driver on duckdb-rs`._
5. **Conformance and CI on DuckDB.**
   - **Lands.** `Profile` fields for savepoints, isolation, and foreign-key actions (the other profiles keep today's behavior); a DuckDB seed with sequences started past the seed ids; the harness; `just test-duckdb`; a CI job (in-process, no service).
   - **Validation.** The whole suite passes on DuckDB 2.0.1 with no case skipped; the other six suites still pass.
   - _Commit: `test(conformance): run the suite on DuckDB`._
6. **The CLI on DuckDB.**
   - **Lands.** An opt-in `duckdb` feature (U3), the URL schemes of P10, `Engine::Duckdb`, and `database:create`, `drop`, and `reset` on a file (as SQLite).
   - **Validation.** A live run of `migration:run`, `migration:status`, `migration:rollback`, `seed:run`, `sql`, and `database:*` against a scratch file under `/tmp`, with the feature on; a build with it off. `security-review`.
   - _Commit: `feat(cli): connect to DuckDB`._
7. **Packaging `kiseri-duckdb`.**
   - **Lands.** `publish = true`, licenses and the third-party notices (P14), docs.rs metadata, README, the publish order in `crates/AGENTS.md`, `deny.toml`, and the MSRV job covering the crate.
   - **Validation.** `cargo publish --workspace --dry-run --locked` packages nine crates; `cargo deny check`; `cargo +1.90.0 check -p kiseri-duckdb --all-features`.
   - _Commit: `chore(duckdb): package kiseri-duckdb for publishing`._
8. **Docsite and READMEs for DuckDB.**
   - **Lands.** The DuckDB page shipped in both languages (install, open, the sequence key, what is refused and why, the single-writer model, the build cost); installation, the drivers index, limitations, roadmap, comparison, FAQ, the homepage copy, the CLI pages, and `## Unreleased`. Every Rust snippet runs.
   - **Validation.** `just docsite-build`, `check-locales.mjs`, `rumdl check .`.
   - _Commit: `docs: document DuckDB`._
9. **Agent docs sync and handover.**
   - **Lands.** K-rows and D77 current; `shape.md`, `rust.md`, `crates/AGENTS.md`, `index.md`; roadmap-00002 DR-2 landed; a handover; this plan's phases marked done. The plan moves to `archive/` after the release, as plan-00018 did.
   - _Commit: `docs: record the DuckDB release in the ledger`._
10. **Final validation and release of v0.6.0.** The test matrix over the tree, then `ship` on the owner's word. _Commit: the release commit._

## Test matrix

| What | How | Green |
| --- | --- | --- |
| Gates | `just verify` | 0 warnings, all green |
| Features | `cargo hack check --workspace --each-feature` | Every feature set builds |
| MSRV | `cargo +1.90.0 check --workspace --all-features` | Builds |
| SQL snapshots | Snapshot tests per dialect | Other dialects byte-identical; DuckDB covers every form it runs or refuses |
| Databases | `just test-sqlite`, `test-turso`, `test-libsql`, `test-pg`, `test-mysql`, `test-mariadb`, `test-duckdb` | Every case passes, none skipped |
| CLI | Live runs on DuckDB against a scratch file | Migrations, seeds, `sql`, `database:*` behave |
| Supply chain | `cargo deny check`, `cargo audit` | Clean, or each ignore approved |
| Publish | `cargo publish --workspace --dry-run --locked` | Nine crates package |
| Semver | `cargo semver-checks` | Report read; breaking items in the release notes |
| Docsite | `just docsite-build`, `check-locales.mjs`, `rumdl check .` | Green |
| Security | `security-review` over the statement guard and the CLI URLs | No critical or high finding open |

## Explicitly out of scope

- **DuckDB 1.x** (U2) and **`duckdb-neo`** (U1).
- **A pool of connections** (U4) and **multi-process writes** (Quack).
- **Arrow, the Appender, Parquet, `httpfs`, and loadable extensions** in Kiseri's API.
- **Windows**, as for the other drivers (RI-7).
- **A `create sequence` builder**: Kiseri has no sequence builder, so a key's sequence is raw SQL.
