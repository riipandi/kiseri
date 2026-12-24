---
status: done
created: 2026-12-23T16:28:15+07:00
updated: 2026-12-24T23:16:25+07:00
releases:
    - version: v0.9.0
      scope: kiseri-clickhouse (ClickhouseDialect and its driver on the official client), the core hooks ClickHouse needs, ClickHouse in the conformance suite and CI, the CLI on ClickHouse
      phases: 1-10
phases:
    - id: 1
      title: Decision records and the compose service
      status: committed (eaff08f)
      note: the service came up healthy on 26.3 and 26.8, and its user created and dropped a database on both; it creates `kiseri_dev` too, as the other services do
    - id: 2
      title: Core hooks and refusals for ClickHouse
      status: committed (611ffc4)
      note: bare `intersect` and `except` keep duplicate rows on 26.8 and `distinct` removes them; every emitted form ran on 26.8; `just verify` and the eight database suites pass; the builder always names a primary key constraint, so a composite key needs raw SQL on ClickHouse
    - id: 3
      title: The kiseri-clickhouse crate and ClickhouseDialect
      status: committed (74fd82d)
      note: every statement `tests/compile.rs` expects, and the introspector's, ran on 26.3 and 26.8; `migration_lock_needs_session` moves to phase 4 with the lock itself; the README and the license copies stay in phase 7; `not null` in an `alter table` fails on 26.3 and phase 8 documents it
    - id: 4
      title: The ClickHouse driver
      status: committed (ef1a4c0)
      note: `tests/driver.rs` (14 tests) passes on 26.3 and 26.8; a plain insert goes through `input(..)` and two default settings were added, which corrects P2 and P3 (D80); a statement is refused above 1,000 parameters
    - id: 5
      title: Conformance and CI on ClickHouse
      status: committed (96dc8b6)
      note: the 119 cases pass on 26.3 and 26.8 with eleven new `Profile` fields (K216); the suite found three faults of the crate, all fixed: K213, K214, and a build that failed when another crate turns on a feature of `kiseri` this one leaves off, and an alias rule phase 8 documents (K215); `Vec<u8>` reads text (K208); `Seed::run` was refused until phase 6
    - id: 6
      title: The CLI on ClickHouse
      status: committed (306b86a)
      note: seeds run without a transaction (K218); five CLI tests pass on 26.3 and 26.8; the `clickhouse` feature is off by default until phase 7 decides P14; `security-review` found nothing; the CLI pages of the docsite are done, so phase 8 has the rest
    - id: 7
      title: Packaging and the release builds
      status: committed (1684415)
      note: P14: `clickhouse` is a default feature, because the four release targets built with it (Linux at glibc 2.17; binaries of 29 to 35 MB); eleven crates package; MSRV and `cargo deny` pass
    - id: 8
      title: Docsite and READMEs for ClickHouse
      status: committed (7f24751)
      note: the six Rust snippets of the page ran on 26.3 and 26.8 and are the same in both languages; site build and `check-locales.mjs` pass
    - id: 9
      title: Agent docs sync, ledger close, and handover
      status: committed (d746719)
      note: DR-3 landed, handover-00023 written, handover-00022 archived
    - id: 10
      title: Final validation and release of v0.9.0
      status: done
      note: released as v0.9.0 on 2026-12-24 (PR #100 at `6991e13`, release PR #101 at `f44ab43`); CI found a flaky driver test on 26.8, which looked for the digits `16` in a message that holds the table's random UUID (`ee130d6`)
---

# Ship ClickHouse in v0.9.0

## Objective

Kiseri runs on ClickHouse (roadmap-00002 DR-3). This plan adds:

- a new crate `kiseri-clickhouse` with `ClickhouseDialect` (compiler, adapter, introspector) and `ClickhouseDriver` on the official `clickhouse` client;
- the core hooks ClickHouse's SQL needs, each keeping today's behavior by default;
- the conformance suite on ClickHouse in CI;
- ClickHouse URLs in the `kiseri` command.

It ships as one release, v0.9.0, on `feat/clickhouse-driver`. The boundary: no builder that only ClickHouse has, no change to the migration table's columns, and no change to the SQL any other dialect emits.

## Current state (verified in the tree, 2026-12-23, `main` at `cbde48e`, v0.8.0)

- **No ClickHouse code.** `grep -rli clickhouse crates compose.yaml` finds nothing. The docsite has a planned page in both languages (`docsite/docs/0.x/en/guide/drivers/official/clickhouse.md`).
- **The placeholder hook sees no value.** `append_value` calls `get_current_parameter_placeholder(number)` (`crates/kiseri/src/query_compiler/default_query_compiler.rs:592-596`, hook at `:295`). ClickHouse's `{p1:Int64}` needs the value's type.
- **`update` and set operations are printed whole** (`update_query` at `:1157`, `set_operation` at `:1816`), with no hook for `alter table .. update`, `union distinct`, or a wrapped set operation.
- **A driver can see the statement's tree:** `CompiledQuery::query` is the `RootNode` (`crates/kiseri/src/query_compiler/compiled_query.rs:17`), so it can recognize an insert of plain values.
- **The adapter has no flag for transactions.** It has flags for `returning`, transactional DDL, savepoints, isolation levels, and `if not exists` (`crates/kiseri/src/dialect/dialect_adapter.rs:17-51`).
- **The migrator refuses a driver whose `keeps_session` is false** (`crates/kiseri/src/migration/migrator.rs:273`), because every lock so far lives in a session or is renewed on one connection. It runs a migration outside a transaction when `supports_transactional_ddl` is false.
- **`modify_end` already takes an engine clause** on `create table` (`crates/kiseri/src/schema/create_table_builder.rs:234`), and `sql::raw` takes any column type.
- **Ledgers.** K-rows end at K197 and D-rows at D79. The MSRV is 1.90. `hyper` 1 and `rustls` with `ring` are in the lock.

Research: `research/clickhouse.md` (client crates, limits, values, cancellation, errors, lock candidates, versions) and `research/clickhouse-dialect.md` (every probed form). Kysely has no ClickHouse dialect, so each choice below is Kiseri's own and gets a K-row from K198.

## Approval

The owner approved Phase 1 on 2026-12-23 ("Commit, push, lalu mulai fase 1"), after the plan with its open picks was put to them. That accepts P1 to P16 as recommended. The owner approved Phase 2 on 2026-12-23 ("Go ahead"). The owner approved Phase 3 on 2026-12-23 ("Go ahead"). The owner approved Phase 4 on 2026-12-23 ("Go ahead"). The owner approved Phase 5 on 2026-12-23 ("Lanjut fase 5"), and with it that `Vec<u8>` reads text on every driver. The owner approved Phase 6 on 2026-12-23 ("Lanjut fase 6"), and with it that a seed runs without a transaction on ClickHouse (K218, a new `DialectAdapter::supports_transactions`) and that a select alias that hides a column stays as ClickHouse reads it (K215), which Phase 8 documents. The owner approved Phases 7 to 10, the merge, and the release on 2026-12-24 ("Kerjakan semua sisa pekerjaan kemudian ship"); the tag push is still asked for on its own. D80 holds the picks (`architecture.md`).

## Owner picks (2026-12-23)

The owner took the recommendation on all four.

| ID | Question | Pick |
| --- | --- | --- |
| U1 | Client and dependency | `clickhouse =0.15.3`, `default-features = false`, features `rustls-tls-ring` and `rustls-tls-webpki-roots`, in a new crate `kiseri-clickhouse`. Six new crates in the lock, no `aws-lc`. This approves the crate and the dependency. Rejected: `klickhouse` (native TCP, community, not probed), or our own client on `hyper` 1. |
| U2 | `update` | Compile to `alter table "t" update .. where ..`, sent with `mutations_sync` so the call returns when the change is applied. It runs on every `MergeTree` table, rewrites data parts, and cannot change a key column. Rejected: the native `update`, which fails with code 48 unless the table was created with two settings, or refusing `update_table`. |
| U3 | A column with no `not_null()` | Leave it as ClickHouse reads it: not nullable, and a null insert fails. Nullable columns are written `sql::raw("Nullable(String)")`. Rejected: make them nullable as on the other databases, through `data_type_default_nullable`. |
| U4 | Migration lock | `create table` as a mutex, dropped at the end of the run. If the process dies, the table stays and the next run fails with an error that names the table to drop. Rejected: no lock and a warning in the docs. |

## Open picks (accepted as recommended, 2026-12-23)

| ID | Question | Recommendation |
| --- | --- | --- |
| P1 | Binding values | Server-side parameters. The compiler prints `{p1:Int64}` through a new hook that sees the value: `Int64`, `Float64`, `Bool`, `String`, `Date32`, and `DateTime64(6, 'UTC')`; null is `Nullable(String)`; UUID, JSON, and bytes are `String`. Rejected: escaped literals in the SQL for every query, as the community Kysely dialect does, because a mistake in the escaping is an injection. |
| P2 | Inserts and the 1,000-parameter limit | An insert whose rows are all bound values, with no `default`, expression, or bytes, is sent as `insert into .. format JSONCompactEachRow` with the rows as data. That has no parameter limit and keeps values out of the SQL. `compile()` still shows the `values` form. Any other statement above 1,000 parameters fails in the driver with an error that states the limit, before it is sent. Rejected: `TabSeparated` (stores null as an empty string with no error) and switching form by size (two behaviors for one builder call). |
| P3 | Settings sent with each request | `join_use_nulls=1`, `input_format_null_as_default=0`, `cast_keep_nullable=1`, `mutations_sync=1`. Without the first two, joins and null inserts return or store wrong values silently. The builder's `setting(name, value)` adds or overrides one, and `default_settings(false)` sends none, for a user with `readonly = 1`. |
| P4 | Set operations | `union`, `intersect`, and `except` print `distinct` when `all` is not asked for. A combined query with its own `order by` or `limit` is wrapped in `select * from (..)`, because ClickHouse gives a trailing `limit` to the last operand. |
| P5 | `update` and `delete` with no `where` | Print `where true`, which ClickHouse requires. |
| P6 | Transactions | `begin_transaction` returns an error saying that ClickHouse has no transactions; savepoints and isolation levels are refused through the existing flags. Rejected: running the body without a transaction, which would drop the rollback silently. |
| P7 | Refusals at `compile()` | `returning`, every upsert form, `merge`, row locks, lateral joins, multi-table `update` and `delete`, `update from`, `unique`, foreign keys, named primary keys, auto-increment and identity, JSON path operators, explain formats, and `create temporary table` through existing or new `Clause` variants. `rename to` compiles to `rename table`. |
| P8 | Sessions | None. Each statement is an HTTP request of its own, so temporary tables and `set` do not carry over; the docs say so. The adapter tells the migrator that its lock needs no session (a new method, off by default), so `Driver::keeps_session` can be false truthfully. |
| P9 | Cancellation | Each statement gets a `query_id`. `CancelQuery` and `KillSession` close the request and send `KILL QUERY .. ASYNC` from a task; `IgnoreQuery` lets the statement finish on a task. |
| P10 | Row counts | Inserts report `written_rows` or the rows sent. `update` and `delete` report `None`, because the server says 0. |
| P11 | Values read | Integers to `I64`, and one past `i64::MAX` is refused with advice to cast, as `kiseri-mysql` does. `Decimal`, 128-bit and wider integers, `Enum`, and `IPv4`/`IPv6` as text. `Array`, `Map`, and `Tuple` as JSON with the `json` feature. `Date`, `DateTime`, and `DateTime64` through `jiff`. A type the decoder does not know is an error that names it. |
| P12 | Errors | The code is parsed from the server's text. Mapped kinds: 60 missing table, 53 (with its null text) and 349 not null, 469 check. The check message carries row values, so the driver removes them, as the SQL Server driver does. |
| P13 | URLs | `clickhouse://user:pass@host:port/db` over plain HTTP (8123), and `clickhouses://` over TLS (8443). The driver and the CLI take both and mask the password. |
| P14 | CLI feature | `clickhouse` is a default feature if Phase 7 builds the four release targets with it, otherwise opt-in. |
| P15 | Server versions | 26.3 and 26.8, the two long-term releases, both in CI. ClickHouse Cloud, clusters, and replicated tables are documented as untested. |
| P16 | Migrations | The table keeps its columns and has no unique key, so the lock is what prevents a duplicate row. A failed migration is not rolled back, as on MySQL. |

## Execution rules

- One branch, `feat/clickhouse-driver`, and one draft pull request. Each phase is one commit with the message below, pushed once the owner approves the phase. Merging and tagging wait for the owner's word, through `ship`.
- New public items end their doc comment with `Since v0.9.0.`. Each difference gets its K-row in the commit that lands it.
- Docs land in both languages, through the `clarity` skill. Sample data follows `rules.md`.
- Ask before adding a public item beyond this plan, a dependency beyond U1, or any change to another dialect's SQL.
- Phases 2 and 4 carry the most risk. Undo for Phase 4: drop the driver module and keep Phase 3's compile-only dialect.

## Phases

1. **Decision records and the compose service** (`executor`).
   - **Lands.** D80 with U1 to U4 and P1 to P16; the dependency in `rules.md`; a `clickhouse` service in `compose.yaml` on `127.0.0.1:8123` (`${CLICKHOUSE_VERSION:-26.8}`, user, password, and database as the other services) with a healthcheck; `CLICKHOUSE_URL` in `.env.example`.
   - **Validation.** `docker compose up --wait clickhouse` on 26.3 and 26.8; `just format-check`.
   - _Commit: `docs: record the ClickHouse picks and add its compose service`._
2. **Core hooks and refusals for ClickHouse** (`engineer`; P1, P4, P5, P7, P8, U2).
   - **Lands.** Hooks for a placeholder that sees its value, the `distinct` keyword, the wrapped set operation, `alter table .. update`, the required `where`, `rename table`, and a lock that needs no session; the new `Clause` variants; one K-row each.
   - **First check.** `intersect` and `except` with duplicate rows, which the research did not run.
   - **Validation.** Snapshots for each hook on a compile-only test dialect; every existing snapshot unchanged; the eight database suites.
   - _Commit: `feat(core): add hooks and refusals for ClickHouse`._
3. **The `kiseri-clickhouse` crate and `ClickhouseDialect`** (`executor`).
   - **Lands.** `ClickhouseDialect`, `ClickhouseQueryCompiler` (backslash and quote escaping in identifiers and strings), `ClickhouseAdapter`, and `ClickhouseIntrospector` on `system.tables` and `system.columns`; the type names `uuid` and `json` mapped to `UUID` and `JSON`, and `timestamp` to `DateTime64(6)`.
   - **Validation.** SQL and parameter snapshots for every form that runs or is refused; each emitted form run against the compose service; an escaping test with quotes, backslashes, and a trailing backslash.
   - _Commit: `feat(clickhouse): add the ClickHouse dialect`._
4. **The ClickHouse driver** (`engineer`).
   - **Lands.** `ClickhouseDriver` (`connect`, `builder`), settings (P3), parameters and JSON rows (P1, P2), `RowBinaryWithNamesAndTypes` decoding and streaming (P11), cancellation (P9), counts (P10), errors (P12), and the lock (U4). The features `driver` (default), `json`, `uuid`, and `jiff`.
   - **Validation.** Integration tests: every value type both ways; null into a non-nullable column by both insert paths; a fractional timestamp into `DateTime` on 26.3; 100,000 rows in one insert; 1,001 parameters refused; a mid-stream error; a dropped `select` and a dropped mutation; two concurrent migrators; a migrator dropped half-way. Then `security-review`.
   - _Commit: `feat(clickhouse): add the ClickHouse driver`._
5. **Conformance and CI on ClickHouse** (`engineer`).
   - **Lands.** `Profile` fields for a database without transactions, unique keys, or update counts, each named in the commit; the seed; `just test-clickhouse`; a CI job for 26.3 and 26.8. A case that cannot apply is turned off by its field and asserts the refusal where there is one.
   - **Validation.** The suite passes on both versions; the other eight still pass.
   - _Commit: `test(conformance): run the suite on ClickHouse`._
6. **The CLI on ClickHouse** (`engineer`).
   - **Lands.** The `clickhouse` feature, the URLs (P13) with masking, `database:create`, `drop`, and `reset`, `migration:fresh`, and the remote-host confirmation.
   - **Validation.** A live run of the migration, seed, `sql`, and `database:*` commands on a scratch database; a build with the feature off; `security-review`.
   - _Commit: `feat(cli): connect to ClickHouse`._
7. **Packaging and the release builds** (`executor`).
   - **Lands.** README, licenses, docs.rs metadata, the publish order, and the MSRV job; P14 decided.
   - **Validation.** `cargo publish --workspace --dry-run --locked` packages eleven crates; `cargo deny check`; `cargo +1.90.0 check -p kiseri-clickhouse --all-features`; `cargo zigbuild` of `kiseri-cli` for the four release targets.
   - _Commit: `chore(clickhouse): package kiseri-clickhouse for publishing`._
8. **Docsite and READMEs for ClickHouse** (`executor`).
   - **Lands.** The ClickHouse page in `en/` and `id/`: connecting, settings, engines through `modify_end`, nullable columns, what differs from the other databases, `update` as a mutation, large inserts, no transactions, the migration lock and how to clear it, versions. Updates to the drivers index, limitations, roadmap, comparison, FAQ, homepage, CLI pages, the custom dialect page, `PRODUCT.md`, and `## Unreleased`. Every Rust snippet runs.
   - **Validation.** `just docsite-build`, `check-locales.mjs`, `just format-check`.
   - _Commit: `docs: document ClickHouse`._
9. **Agent docs sync, ledger close, and handover** (`executor`).
   - **Lands.** K-rows and D80 checked against the tree; `shape.md`, `rust.md`, `crates/AGENTS.md`, `index.md`; DR-3 landed; handover-00023.
   - **Validation.** `just format-check`; no dangling reference.
   - _Commit: `docs: record the ClickHouse driver in the ledger`._
10. **Final validation and release of v0.9.0** (`tester`, then `ship` on the owner's word). The test matrix, then the release; the plan moves to `archive/` in a docs pull request. _Commit: the release commit._

## Test matrix

| What | How | Green |
| --- | --- | --- |
| Gates | `just verify` | 0 warnings, all green |
| Features | `cargo hack check --workspace --each-feature` | Every feature set builds |
| MSRV | `cargo +1.90.0 check --workspace --all-features` | Builds |
| SQL snapshots | Snapshot tests per dialect | Other dialects byte-identical |
| Databases | The eight existing `just test-*` suites and `just test-clickhouse` | Every case passes; ClickHouse on 26.3 and 26.8 |
| CLI | Live run on a scratch ClickHouse database | Migrations, seeds, `sql`, `database:*` behave |
| Release builds | `cargo zigbuild` for the four targets | Builds, or P14 falls back to opt-in |
| Supply chain | `cargo deny check`, `cargo audit` | Clean, or each ignore approved |
| Publish | `cargo publish --workspace --dry-run --locked` | Eleven crates package |
| Semver | `cargo semver-checks` | Report read; breaking items in the release notes |
| Docsite | `just docsite-build`, `check-locales.mjs` | Green |
| Security | `security-review` over escaping, binding, errors, and the CLI URLs | No critical or high finding open |

## Explicitly out of scope

- ClickHouse Cloud, clusters, `on cluster`, and replicated tables as tested targets.
- Builders that only ClickHouse has: engines, `final`, `prewhere`, `sample`, `array join`, `limit by`, and `settings`. Raw SQL and `modify_end` cover them.
- Sessions and temporary tables, the native TCP protocol, compression, and an async inserter.
- New `Value` variants for arrays, maps, or wide integers.
- An unlock command in the CLI.
