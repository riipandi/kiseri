---
status: approved
created: 2026-12-22T15:00:00+07:00
updated: 2026-12-22T21:47:17+07:00
releases:
    - version: v0.7.0
      scope: kiseri-mssql (MssqlDialect and its driver on tiberius), the core hooks T-SQL needs, SQL Server in the conformance suite and CI, the CLI on SQL Server
      phases: 1-10
phases:
    - id: 1
      title: Research, decision records, and the compose service
      status: done
    - id: 2
      title: Core hooks and refusals for T-SQL
      status: done
    - id: 3
      title: The kiseri-mssql crate and MssqlDialect
      status: done
    - id: 4
      title: The SQL Server driver
      status: done
    - id: 5
      title: Conformance and CI on SQL Server
      status: done
    - id: 6
      title: The CLI on SQL Server
      status: done
    - id: 7
      title: Packaging and the release builds
      status: done
    - id: 8
      title: Docsite and READMEs for SQL Server
      status: done
    - id: 9
      title: Agent docs sync and handover
      status: done
    - id: 10
      title: Final validation and release of v0.7.0
      status: pending
---

# Ship SQL Server in v0.7.0

## Objective

Kiseri runs on SQL Server (roadmap-00002 DR-6). This plan adds:

- a new crate `kiseri-mssql` with `MssqlDialect` (compiler, adapter, introspector) and `MssqlDriver` on `tiberius`;
- the core hooks T-SQL needs, so that `limit`, `offset` and `returning` keep one API across dialects;
- the conformance suite on SQL Server 2022 and 2025 in CI;
- `mssql://` in the `kiseri` command.

It ships as one release, v0.7.0, on `feat/mssql-driver`.

The boundary:

- no SQL Server 2019 and no Azure SQL Edge;
- no Windows, Kerberos or Entra authentication in this release;
- no new public builder that only T-SQL has (`top`, `output`, `fetch`);
- no change to the migration table's columns;
- no change to the SQL any other dialect emits.

## Current state (verified in the tree, 2026-12-22, `main` at `3023f14`, v0.6.0)

- **No SQL Server code.**
  - `crates/` holds `kiseri`, `kiseri-cli`, `kiseri-conformance`, `kiseri-duckdb`, `kiseri-libsql`, `kiseri-macros`, `kiseri-mysql`, `kiseri-postgres`, `kiseri-sqlite` and `kiseri-turso`.
  - The docsite has planned pages for MSSQL.
  - `compose.yaml` gains its `mssql` service in Phase 1 (see below).
- **The printer hard-codes six shapes that T-SQL rejects** (`research/mssql-dialect.md`, section 2):
  - `limit`/`offset`;
  - `returning`, which T-SQL writes as `output inserted.x` in the middle of the statement;
  - `with recursive`, where the keyword is a syntax error;
  - `delete .. using`, which T-SQL writes with `from`;
  - the savepoint SQL, `save transaction` with no release;
  - the migrator's `create table if not exists` and its `timestamp` column, which on SQL Server is a `rowversion` that rejects inserts.
- **Existing hooks cover the rest:** quoting, booleans and string immediates, cast type names, identity, and `current_schema_query`.
- **Refusals already exist** for most forms T-SQL lacks. These include `OnConflict`, `InsertOrAction`, `OnDuplicateKeyUpdate`, `ReplaceInto`, `RowLock`, `ForShare`, `KeyRowLock`, `MaterializedCte`, `LateralJoin`, `FilterWhere`, `BetweenSymmetric`, `IntersectAll`, `ExceptAll`, `DistinctOn`, `Deferrable`, `Unsigned`, `ExplainFormat`, `JsonPath` and `JsonOperatorChain` (`crates/kiseri/src/query_compiler/default_query_compiler.rs`).
- **The adapter** has `supports_returning`, `supports_transactional_ddl`, `supports_savepoints`, `supports_isolation_levels`, `current_schema_query`, and the acquire, renew and release migration lock (`crates/kiseri/src/dialect/dialect_adapter.rs:15-90`).
- **The closest driver is `kiseri-mysql`.** It is async and tokio only, with a deadpool core and Kiseri's own manager. A task owns each statement because the client is not cancel-safe, and cancellation goes through a second connection (`crates/AGENTS.md`, `kiseri-mysql` driver).
- **`crates/AGENTS.md` rules out `aws-lc-rs` and `native-tls`.** The rule is written for `kiseri-mysql`, and U1 needs an exception for `kiseri-mssql`.
- **Ledgers.**
  - K-rows end at K171 and D-rows at D77 (`architecture.md`).
  - The workspace is at 0.6.0 and the MSRV is 1.90.
  - Issue-00012 (DuckDB linker warnings) is open.

Research:

- `research/mssql.md` covers the crate: tiberius against `mssql-tds`, `mssql-rs`, `sqlx-oldapi` and `odbc-api`. It includes probes on SQL Server 2022 for placeholders, `OUTPUT`, transactions, cancellation, TLS, `sp_getapplock`, error numbers and types, plus how Kysely, SQLx, sqlx-oldapi, Quaint, SeaORM X and Diesel handle MSSQL, the compose service, and the CI window.
- `research/mssql-dialect.md` covers the dialect: Kysely's MSSQL dialect at `5c32a230` file by file, every form the default compiler writes against T-SQL (probed on 2022, with the version-sensitive forms on 2019 and 2025), transactions and errors, the migrator, the introspector, a draft `Profile`, the failing cases, and prior art.

## Approval

The owner approved phases 1 to 3 on 2026-12-22 ("Mulai fase 1,2,3"). That accepts the open picks P1 to P15 as recommended and records U1 to U4. The owner approved phases 4 to 6 on 2026-12-22. The owner approved phases 7 and 8 on 2026-12-22, on condition that CI is green on the branch (it was, on `f18c007`, after the rustls fix below). The owner approved phases 9 and 10 on 2026-12-22. Phase 10 is the release, run on the owner's word through `ship`. D78 holds the picks (`architecture.md`).

## Owner picks (2026-12-22)

| ID | Question | Pick |
| --- | --- | --- |
| U1 | Engine and TLS | `tiberius` pinned at `=0.13.0`, `default-features = false`, features `rustls` and `tds80`. This approves the dependency and grants `kiseri-mssql` an exception to the `aws-lc-rs` rule, since tiberius's `rustls` always pulls `aws-lc-sys`. Rejected: tiberius with `native-tls` (OpenSSL on Linux), `mssql-tds` (tokio `full`, OpenSSL, no MSRV, fast churn), and `mssql-rs` (MSRV 1.95). |
| U2 | Supported servers | SQL Server 2022 and 2025, both in CI. 2019 users get a documented gap: no `is distinct from`, `greatest`/`least` or `json_object`, and its mainstream support ended 2025-03-01. |
| U3 | `limit` and `offset` | Always `offset .. rows fetch next .. rows only`. A limit with no offset gets `offset 0 rows`, and a query without `order by` gets `order by (select null)`, or `order by 1` when it is a set operation or a `select distinct` (amended 2026-12-22: the server rejects `(select null)` there, errors 104 and 145). Correct in subqueries too; `limit 0` is a server error (10744). |
| U4 | `returning` | It compiles to `output inserted.x` (insert, update) or `output deleted.x` (delete) in T-SQL's position, and `returning *` becomes `inserted.*`/`deleted.*`. A table with an enabled trigger rejects it (error 334), and the docs say so. |

## Open picks (recommendations; the owner's approval of this plan accepts them unless changed)

| ID | Question | Recommendation |
| --- | --- | --- |
| P1 | Upsert | Refuse `on conflict`, `insert ignore`, `on duplicate key update` and `replace into` at `compile()` through the existing clauses. `merge_into` stays, ended with the `;` T-SQL needs, as Kysely's compiler does (`mssql-query-compiler.ts:105-108`). Phase 2 proves Kiseri's merge output runs. |
| P2 | How the core admits the T-SQL shapes | Targeted, default-keeping hooks on `DefaultQueryCompiler` and `DialectAdapter`, one per shape, as `index_using_before_on` and `parenthesize_json_reference` are. Phase 2 lists each new public hook in its commit and its K-row. Rejected: an overridable `Printer`, and a copied compiler. |
| P3 | A second statement in raw SQL | T-SQL separates statements by keyword as well as `;`, so no scan can be exact. A `Profile` field says the driver does not reject a second statement, and the docs say `sql::raw` takes trusted text only, as everywhere. `security-review` closes Phases 4 and 6. Rejected: a T-SQL tokenizer. |
| P4 | Column types | Add `nvarchar(n)`, `nvarchar(max)`, `varchar(max)`, `bit`, `uniqueidentifier`, `datetime2` and `datetimeoffset` to the validated allow-list (`operation_node/data_type_node.rs`). A dialect hook maps the portable names: `boolean` to `bit`, `uuid` to `uniqueidentifier`, `text` to `nvarchar(max)`, `timestamp` to `datetime2`, `timestamptz` to `datetimeoffset`, `json` to `nvarchar(max)`. |
| P5 | Savepoints | `save transaction <name>`. `rollback_to_savepoint` runs `rollback transaction <name>` and then `save transaction <name>` again, because T-SQL consumes the savepoint. `release_savepoint` sends nothing. Names are checked against T-SQL's 32-character limit. Phase 4 verifies the re-save in one script. |
| P6 | Session settings | Leave `XACT_ABORT` off, the server default, so a failed statement leaves the transaction open, as Kysely's driver does. Send an explicit isolation level on every `begin`, since a level persists on a pooled session (`research/mssql.md`, section 3.2). `READ_COMMITTED_SNAPSHOT` is on in the test database only (compose and CI). |
| P7 | Cancellation | Each statement runs on a task that owns its connection, as `kiseri-mysql` does. `CancelQuery` and `KillSession` both send `KILL <spid>` from a control connection (SQL Server has no `KILL QUERY`) and discard the session. `IgnoreQuery` drops the held task. Tiberius's own `cancel_query` breaks the connection after a dropped future (tiberius-rs/tiberius#459). |
| P8 | Placeholders and the migrator | Placeholders are `@P1`, `@P2`, ..., because tiberius hard-codes them and Kysely's `@1` fails with error 137. The migration table's `executed_at` is `datetime2` through the column-type hook. The migrator's casts use `nvarchar(max)`. The table is guarded by `if object_id(..) is null`, because T-SQL has no `create table if not exists`. |
| P9 | Errors | Unique 2627 and 2601, not null 515, missing table 208. 547 covers both a foreign-key and a check violation, so the kind is read from the message's `FOREIGN KEY` or `CHECK` constraint word. `code()` is the number as text. The duplicate-key message carries the value (`The duplicate key value is (..)`), so the driver rewrites it, as `kiseri-duckdb` does. |
| P10 | Migration lock | `sp_getapplock` with `@LockOwner = 'Session'` and `@LockTimeout = 0`, polled like the MySQL `get_lock` lock (D76 M9), on a resource named from the database and migration table. `sp_releaseapplock` releases it, and it dies with its session. |
| P11 | Values | `bit` to `bool`. `datetime2`, `datetimeoffset`, `date` and `time` are decoded from tiberius's raw column data into `jiff` behind the `jiff` feature; tiberius's `chrono` and `time` features stay off. `uniqueidentifier` to `uuid`. `decimal` and `money` as exact text. JSON as `nvarchar(max)` text. `insert_id` is `None`, and `returning` reads keys. |
| P12 | Connection strings | The driver's builder takes a URL `mssql://user:pass@host:port/db?encrypt=..&trust_server_certificate=..` and an ADO string (tiberius parses it). The CLI takes `mssql://` only. A password, token and ADO `Password=` are masked everywhere the URL prints. |
| P13 | CLI feature | `mssql` is a default feature of `kiseri-cli` (like `mysql`) if Phase 7 builds the four release targets with `aws-lc-sys` under `cargo zigbuild`. Otherwise it is opt-in (like `duckdb`) until that works. |
| P14 | Introspector | It reads `sys.tables`, `sys.views`, `sys.columns`, `sys.types`, `sys.default_constraints` and `sys.identity_columns`, filtering out system schemas. An identity column is auto-incrementing with no default value. |
| P15 | `alter table` and DDL | `add` without the `column` keyword, and one `add` per statement where T-SQL needs it. `alter column` writes no `type` keyword. `drop column` on a column with a default constraint fails on the server, and the docs say so. `create table .. if not exists` and `create index if not exists` refuse at `compile()` (`Clause::CreateIndexIfNotExists` and a new table clause). |

## Decisions

- **The compiler is the default one, plus Phase 2's hooks.**
  - `MssqlQueryCompiler` turns on `[ ]` quoting with `]]` escaping, `1`/`0` booleans, `N'..'` string immediates, and the type mapping.
  - It uses `@P` placeholders, offset/fetch, `output`, and `with` without `recursive`.
  - `delete .. from` replaces `using`, and `merge` ends with `;`.
  - It also uses the existing refusals listed under Current state.
- **The adapter.**
  - `supports_returning` and `supports_transactional_ddl` are true; DDL rolls back on 2022 (`research/mssql.md`, section 3.2).
  - `supports_savepoints` and `supports_isolation_levels` are true, with snapshot isolation on a database that allows it.
  - `current_schema_query` is `select schema_name()`, and the migration lock is P10's.
- **The driver** follows P5 to P9 and P11 and P12. It uses its own deadpool-core manager and recycles a connection with `select 1`. TLS is required by default, and `trust_server_certificate` is opt-in, because SQL Server's auto-generated certificate is self-signed and rustls refuses it.
- **Kysely differences** get K-rows from K172 in the phase that lands them. `research/mssql-dialect.md`, section 8, lists the candidates: pagination, `returning`, quoting, booleans and `N''`, `recursive`, `delete from`, savepoints, the lock, the migration table, the introspector, the refusals, `alter table`, types, `@P` placeholders, and cancellation by `KILL`.
- **Emitted SQL.** The output of SQLite, Postgres, MySQL, MariaDB, Turso, libSQL and DuckDB does not change, and Phase 2 proves it with the existing snapshots.
- **The compose service (landed with this plan, on the owner's request).**
  - `mssql` runs `mcr.microsoft.com/mssql/server:${MSSQL_VERSION:-2022-latest}` (`linux/amd64`, under Rosetta on Apple silicon) on `127.0.0.1:1433`, with 2 CPUs and 2 GB.
  - Its healthcheck runs an idempotent setup as SA:
    - the throwaway `kiseri`/`kiseri` login with `dbcreator`;
    - `kiseri_test` and `kiseri_dev` owned by it, in `Latin1_General_100_BIN2_UTF8`, so comparisons are case-sensitive as on the MySQL services;
    - `READ_COMMITTED_SNAPSHOT` and `ALLOW_SNAPSHOT_ISOLATION` on `kiseri_test`.
  - `.env.example` gains `MSSQL_URL`. It ran healthy here, and the `kiseri` login created and dropped a database.

## Execution rules

- One branch, `feat/mssql-driver`, and one draft pull request.
  - Each phase is one commit with the message below, pushed without asking once the owner approves the plan.
  - Merging and tagging wait for the owner's word, through `ship`.
- New public items end their doc comment with `Since v0.7.0.`. A Kysely difference gets its K-row in the same commit.
- Docs land with the behavior, in both languages, through the `clarity` skill. `check-locales.mjs` must pass after every docsite change.
- Gates per phase:
  - `just verify` for every phase.
  - Phase 2 (core): all seven database suites (`just test-sqlite`, `test-turso`, `test-libsql`, `test-pg`, `test-mysql`, `test-mariadb`, `test-duckdb`).
  - From Phase 5: `just test-mssql`.
  - Phase 6: a live CLI run.
  - Phases 4 and 6: `security-review`.
  - Docs: `just docsite-build` and `rumdl check .`.
- Ask before:
  - adding a public item beyond this plan;
  - adding a dependency beyond U1;
  - any change to another dialect's SQL.
- Phases 2 and 4 carry the most risk: the printer hooks, and the cancellation and savepoints. Phase 4's undo is to drop the driver module and keep Phase 3's compile-only dialect.

## Phases

1. **Research, decision records, and the compose service.**
   - **Lands.**
     - `research/mssql.md` and `research/mssql-dialect.md`.
     - `rust-drivers.md` points at them.
     - D78 records U1 to U4 and P1 to P15.
     - The `crates/AGENTS.md` and `rules.md` exception for `aws-lc-sys` in `kiseri-mssql`.
     - roadmap-00002 DR-6 marked in progress for v0.7.0.
     - The compose service and `MSSQL_URL`, which land with this plan.
   - **Validation.** `rumdl check .`; `docker compose up --wait mssql` reports healthy.
   - _Commit: `docs: record the SQL Server research and picks`._
2. **Core hooks and refusals for T-SQL** (U3, U4, P1, P2, P4, P5, P8, P15).
   - **Lands.**
     - The compiler hooks:
       - pagination;
       - the `output` position and its `inserted.`/`deleted.` prefix;
       - the `recursive` keyword;
       - `delete .. from`;
       - the `merge` terminator;
       - the type-name mapping;
       - `N''` immediates.
     - The allow-list types.
     - A savepoint SQL hook on the adapter, plus the re-save and release behavior.
     - The migrator's table guard and its `executed_at` type.
     - A table `if not exists` clause.
     - Each item documented, with its K-row.
   - **Validation.**
     - Snapshot tests for each hook and refusal on a compile-only test dialect.
     - Every existing snapshot unchanged.
     - All seven database suites pass.
   - _Commit: `feat(core): add hooks and refusals for SQL Server`._
3. **The `kiseri-mssql` crate and `MssqlDialect`.**
   - **Lands.** `crates/kiseri-mssql` with `MssqlDialect`, `MssqlQueryCompiler`, `MssqlAdapter` and `MssqlIntrospector`, and a `driver` feature on by default, as the other driver crates have.
   - **Validation.**
     - `cargo hack check -p kiseri-mssql --each-feature`.
     - Snapshot tests (SQL text and parameters) for every builder form SQL Server runs or refuses.
     - The forms are spot-checked with `sqlcmd` against the compose service.
   - _Commit: `feat(mssql): add the SQL Server dialect`._
4. **The SQL Server driver.**
   - **Lands.**
     - `MssqlDriver`: `connect(url)` and `builder` (a URL or an ADO string, pool size, wait timeout, TLS options).
     - The deadpool-core manager and the task per statement.
     - Cancellation through `KILL <spid>`.
     - Streaming.
     - Transactions with an explicit isolation level.
     - Savepoints (P5).
     - Errors (P9) and values (P11).
     - The migration lock (P10).
   - **Validation.**
     - Unit tests, including the exact 2022 error texts.
     - Integration tests against the compose service: the redacted duplicate value, a dropped future, a cancelled `waitfor`, a savepoint rolled back twice, and the isolation level reset on a reused connection.
     - `security-review`.
   - **Undo.** Drop the driver module and keep Phase 3.
   - _Commit: `feat(mssql): add the SQL Server driver on tiberius`._
5. **Conformance and CI on SQL Server.**
   - **Lands.**
     - The `Profile` fields: the second statement (P3) and anything else Phase 5 finds, each named in the commit. The other profiles keep today's behavior.
     - An SQL Server seed, using `set identity_insert`.
     - The harness and `just test-mssql`.
     - A CI job with service containers for 2022 and 2025, running the compose setup's SQL as a step.
   - **Validation.** The whole suite passes on 2022 and 2025, with no case skipped. The other seven suites still pass.
   - _Commit: `test(conformance): run the suite on SQL Server`._
6. **The CLI on SQL Server.**
   - **Lands.**
     - The `mssql` feature (P13).
     - `mssql://` URLs (P12) with masking.
     - `Engine::Mssql`.
     - `database:create`, `drop` and `reset` through `create database` and `drop database` (with `alter database .. set single_user with rollback immediate`).
     - The remote-confirmation rule for a non-loopback host.
   - **Validation.**
     - A live run of `migration:run`, `migration:status`, `migration:rollback`, `migration:fresh`, `seed:run`, `sql` and `database:*` against the compose service, in a scratch database.
     - A build with the feature off.
     - `security-review`.
   - _Commit: `feat(cli): connect to SQL Server`._
7. **Packaging and the release builds.**
   - **Lands.**
     - The crate is published, with licenses, docs.rs metadata and a README.
     - `deny.toml`.
     - The MSRV job covers the crate.
     - A `cargo zigbuild` check of `kiseri-cli` with the `mssql` feature for the four release targets. This decides P13's default.
     - The Docker image, if the feature is default.
   - **Validation.**
     - `cargo publish --workspace --dry-run --locked` packages ten crates.
     - `cargo deny check`.
     - `cargo +1.90.0 check -p kiseri-mssql --all-features`.
     - The release workflow builds on a branch run (`workflow_dispatch`, without publishing).
   - _Commit: `chore(mssql): package kiseri-mssql for publishing`._
8. **Docsite and READMEs for SQL Server.**
   - **Lands.**
     - The SQL Server page shipped in both languages. It covers install, connecting with a URL or ADO, TLS and the self-signed certificate, pagination and `order by`, `returning` and triggers, what is refused and why, savepoints, isolation, cancellation by `KILL`, errors, versions, and the 2019 gap.
     - Updates to installation, the drivers index, limitations, roadmap, comparison, FAQ, the homepage copy, the CLI pages, the custom dialect page (the new hooks), and `## Unreleased`.
     - Every Rust snippet runs.
   - **Validation.** `just docsite-build`, `check-locales.mjs` and `rumdl check .`.
   - _Commit: `docs: document SQL Server`._
9. **Agent docs sync and handover.**
   - **Lands.**
     - The K-rows and D78 current.
     - `shape.md`, `rust.md`, `crates/AGENTS.md` and `index.md`.
     - roadmap-00002 DR-6 landed.
     - A handover.
     - This plan's phases marked done.
   - _Commit: `docs: record the SQL Server release in the ledger`._
10. **Final validation and release of v0.7.0.** The test matrix over the tree, then `ship` on the owner's word. Then the plan moves to `archive/` in a docs PR. _Commit: the release commit._

## Phase notes

- **Phase 2 (core hooks), K172 to K180.**
  - The hooks landed as the plan lists them, each default-keeping. Every existing snapshot of the other dialects is unchanged, and the seven database suites pass.
  - Three points differ from the text above:
    - **The migrator's table guard** asks the introspector for its table (the lookup `status` already uses) and creates it without `if not exists`, behind `DialectAdapter::supports_create_if_not_exists`, as Kysely's migrator does. P8 named `if object_id(..) is null`; that needs a raw-text hook with its own literal escaping and adds nothing. K180 records it.
    - **The savepoint name length** (P5, 32 characters) has no client check. The server rejects a longer name with error 103 before it changes anything, and a check would need a new public error or a second adapter method. K179 records it.
    - **`set` and `drop` of `not null` and `default`, `rename column`, and `rename to`** are not refused: they have no `Clause`, and the plan names only the table clause as new. The server answers with a syntax error. K178 records it.
  - **A probe found one claim false, and the owner settled it (2026-12-22).** `order by (select null)` is not accepted in a set operation or after `select distinct`: SQL Server 2022 answers errors 104 and 145 when the query has a limit and no `order by` of its own. With an `order by` the same queries run. The owner picked `order by 1` for a limited set operation or `select distinct` with no `order by` of its own, and `order by (select null)` everywhere else (`fix(mssql): order a limited set operation or distinct select by its first column`; checked live on 2022, both errors gone). The same pick: the forms without a `Clause` (K178, K183) wait for a real report, and a release savepoint stays a silent no-op (K179).

- **Phase 3 (the crate and its dialect), K181 to K185.**
  - `MssqlDialect`, `MssqlQueryCompiler`, `MssqlAdapter`, and `MssqlIntrospector` landed with the refusals of K183. Differences from the text of the phase:
    - **No `driver` feature and no `tiberius` dependency yet.** The feature would carry nothing until Phase 4, and so would `json`, `uuid`, and `jiff`; the crate has no feature and depends on `kiseri` only. Phase 4 adds them with the driver. The root `Cargo.toml` has no `kiseri-mssql` line either: the workspace dependency is added in Phase 6, when `kiseri-cli` uses it.
    - **No migration lock yet** (P10); the adapter's lock arrives with the driver.
  - **Spot-checks.** Every emitted form ran against the compose `mssql` service (SQL Server 2022) with `sqlcmd`, and so did the introspector's two queries (with the hidden table bound by name, and by name and schema). `sqlcmd` needs `-I` (`QUOTED_IDENTIFIER ON`) for a filtered index; Phase 4 must check the setting `tiberius` sends, because a filtered index and an indexed view need it on. The only failures were the two known ones of Phase 2 (a union, and `select distinct`, with a limit and no `order by`).
  - **Known gaps the server answers with an error:** `then do nothing` in a merge, a generated column without `stored`, `explain` with no format, `set` and `drop` of `not null` and `default`, and the rename forms. Each can get a `Clause` if the owner wants it refused earlier.

- **Phase 4 (the driver), K186 to K192.**
  - `MssqlDriver` (`connect` and `builder`), `MssqlDriverBuilder` (`max_size`, `wait_timeout`, `build`), and `MssqlError` landed with the features `driver` (default), `json`, `uuid`, and `jiff`, the `tiberius =0.13.0` dependency (`default-features = false`, `rustls` and `tds80`), and the migration lock. Differences from the text of the phase:
    - **No TLS methods on the builder.** `tiberius` panics in `trust_cert()` and `trust_cert_ca_bundle()` when both are set, so TLS is the connection string's (`encrypt`, `trust_server_certificate`). K192.
    - **`tokio-util` is a direct dependency** (feature `compat`, `default-features = false`): `tiberius` needs the `futures` I/O traits and tokio's `TcpStream` gets them from it. It was already in the lock through other crates, and `rules.md` lists it.
    - **The pool recycles with `select 1` only after 30 s idle**, as the Postgres pool does, not on every checkout.
    - **The migration lock's resource is `kiseri_migration_<database name>`.** The adapter cannot see the migration table's name, so P10's "database and migration table" is the database alone. K191.
    - **`KILL` needs `ALTER ANY CONNECTION`.** The `kiseri` login lacked it (error 6102), so `compose.yaml`'s setup grants it; a login without it still has its connection closed, and the statement runs until the server notices. K188.
  - **Probes.**
    - `tiberius` sends `QUOTED_IDENTIFIER ON`, `ANSI_NULLS ON`, and `ANSI_PADDING ON`, so a filtered index works (a test creates one); `ARITHABORT` is off.
    - `sp_executesql` with `@params` refuses `create trigger` (error 156), so a statement with no parameter is sent without it. K186.
    - `Value::Null` cannot be one declared type for every column: `nvarchar(4000)` converts to 19 column types and not to `binary`, `varbinary`, or `image` (error 257); `varchar(1)` and `sql_variant` fail for `varbinary` too, and `varbinary(1)` fails for the date, time, and float types. K186 records the limit.
    - The count of a statement is the last `RowsAffected` the server sends, also with a trigger that inserts; an insert with `output` reports rows and no count.
    - `jiff::Timestamp` ends a day short of `9999-12-31` and starts after `0001-01-01`, so dates are computed from the calendar (`civil.rs`) and not through a `Timestamp`.
  - **Bug found by the tests.** A cleanup that killed a statement which had already ended returned the dead connection to the pool through the finished task's result; `cleanup` now closes it.
  - **Not checked.** The `KILL` path of a login without `ALTER ANY CONNECTION` (it needs a second login; the code closes the connection either way), and SQL Server 2025 (Phase 5 runs the suite on it).

- **Phase 5 (conformance and CI), K193.**
  - **Result.** The whole suite (119 conformance cases and 24 driver tests, none ignored or skipped) passes on SQL Server 2022 (RTM-CU28) and 2025 (RTM-CU11) locally, and the seven other suites still pass. `just test-mssql` runs it; CI has a `mssql` job with the two versions as service containers.
  - **`Profile` fields added** (the others keep today's behavior), each in K193: `rejects_second_statement` (P3), `create_table_as`, `alter_table_renames`, `drop_index_if_exists`, `explain`, `duplicate_key_upserts`, and `view_columns_keep_nullability`.
  - **Case changes that apply to every driver:** the migration cases take their text column from `text_type` (`text` fails in a UTF-8 collation), `fill_spells` inserts in batches of 500 rows, the primary key case makes its own table (an identity column takes no explicit key), and the recursive CTE casts its anchor to `cast_integer` (a bound `1` is a bigint).
  - **The seed** uses identity columns and `set identity_insert` in one batch each, as P3 of the research said. The test database has the binary UTF-8 collation and read committed snapshot; the suite turns snapshot isolation on per case.
  - **Bug found by the suite.** A connection whose transaction the server ended (a batch-aborting error such as 4188) went back to the pool while its session still held the migrator's `sp_getapplock`, so the second migrator waited for ever. The driver now closes such a connection (`tests/driver.rs` has the case); K189 records it. The same hole exists in the core for a driver that reports `transaction_ended` while a pinned session holds a lock (the executor releases the connection to the driver and the migrator cannot release the lock); only `kiseri-mssql` reports it for a pinned connection, so the driver closes the connection, and the core is unchanged.
  - **CI.** The job runs the `mssql_setup` script of `compose.yaml` (extracted with `awk`, so the SQL has one copy) inside the service container, then the suite. The images are amd64 and take about 2 GB; the CI result is recorded in the PR.
  - **Timing.** About 40 s on 2022 and 70 s on 2025 under Rosetta.

- **Phase 6 (the CLI), K194.**
  - **Result.** `kiseri --database-url mssql://..` runs `migration:run`, `status`, `rollback`, `reset`, `fresh`, `seed:run`, `sql`, and `database:create`, `drop`, and `reset` against a scratch database on the compose service (2022); `tests/mssql.rs` (module `against_mssql`, `just test-mssql`) covers them, and the CI job runs it.
  - **P13: the feature is opt-in until Phase 7.** `mssql` was off by default in `kiseri-cli`, as `duckdb`, `turso`, and `libsql` are; Phase 7's build of the four release targets decided it (see Phase 7).
  - **Maintenance database.** `database:create` and `drop` connect to `master` (`mssql_maintenance_url`), not to the login's default database, which could be the one being dropped.
  - **`migration:fresh`.** SQL Server has no `cascade`, so the foreign keys of the current schema's tables go first (`drop_mssql_objects`), then the views and tables one at a time; a case in `tests/mssql.rs` has one table that references another.
  - **ADO strings are not a CLI form.** The driver takes one (P12), but `Target::parse` needs `://`, and a string without it prints as `<hidden>`.
  - **Not checked.** A drop that fails after `set single_user` leaves the database single-user (the next `database:drop` clears it; no cleanup is attempted); the build for the four release targets (Phase 7).

- **A fix between Phases 6 and 7: the process-wide `rustls` provider.**
  - **Cause.** `mysql_async` 0.37.1 builds its TLS settings with `ClientConfig::builder()` (`io/tls/rustls_io.rs:46`), which reads the process-wide provider and, when none is installed, picks one from rustls's crate features. A build with `kiseri-mysql`'s `tls` (`ring`) and `kiseri-mssql` (`tiberius` brings `aws-lc-rs`) has both features on, so rustls 0.23.49 panics (`crypto/mod.rs:251`). CI hit it in `kiseri-cli --test mysql` once `mssql` was in the same build. `tiberius` 0.13.0 does not break: `resolve_crypto_provider` uses the installed default and falls back to `aws-lc-rs`.
  - **Fix.** `mysql_async` has no option for a provider, so `options()` in `kiseri-mysql/src/pool.rs` installs `ring` as the default when a URL asks for TLS and none is installed; an application's own `install_default` wins, and `tiberius` then uses whichever is installed. `kiseri-mysql` takes `rustls` directly for it (already in the lock). `crates/kiseri-cli/tests/crypto_provider.rs` fails without the fix and passes with it. `rules.md`, `crates/AGENTS.md`, rustdoc, and both MySQL docsite pages say so.

- **Phase 7 (packaging and the release builds).**
  - **Already in place from earlier phases:** the crate metadata (description, readme, keywords, docs.rs block, no `publish = false`), the licenses, and the root `Cargo.toml` entry.
  - **Landed:** the README (install, quick usage, the C compiler `aws-lc-sys` needs, the license note), the MSRV job's checks of `kiseri-mssql` with and without its driver, and `mssql` in `kiseri-cli`'s default features.
  - **No `THIRD-PARTY-NOTICES`.** The C code `kiseri-mssql` brings (`aws-lc-sys`) is a registry crate that carries its own `LICENSE` and a full SPDX expression (`ISC AND (Apache-2.0 OR ISC) AND Apache-2.0 AND MIT AND BSD-3-Clause AND ..`), which `cargo deny` reads, so nothing hides as DuckDB's vendored code did. `deny.toml` needed no change (`cargo deny check` passed).
  - **Release builds (P13).** zig 0.17.1, the version `release.yml` uses, and the workflow's toolchain, with the features `turso,libsql,mssql` (the release set plus SQL Server), `--locked`, the `dev` profile (the link, the C build, and the glibc check do not depend on the profile): `x86_64-unknown-linux-gnu.2.17` and `aarch64-unknown-linux-gnu.2.17` under `cargo zigbuild`; `x86_64-apple-darwin` and the host `aarch64-apple-darwin` under `cargo build`, as the workflow builds macOS. All four built. The aarch64 Linux binary ran in a container and read `select @@version` from SQL Server 2022 over TLS, so `aws-lc-rs` works under zig's glibc 2.17 link. Decision: `mssql` is a default feature, and the release workflow and the Dockerfile, which build the default features, carry it with no other change. `cargo publish --workspace --dry-run --locked` packages ten crates with `--no-verify`; with verification it fails at `kiseri-mssql`, because the verify build takes `kiseri` 0.6.0 from crates.io, which has none of the new hooks. The verify passes once the workspace is at 0.7.0 (checked in a scratch worktree for `kiseri-macros`, `kiseri`, and `kiseri-mssql`), so Phase 10's version bump decides it. Not run: the `dist` profile build (thin LTO), the `release.yml` branch run, and a Docker build (disk).

- **Phase 8 (docsite and READMEs).**
  - **Pages.** `drivers/official/mssql.md` is written in `en/` and `id/` (install, versions and the 2019 gap, URL and ADO connect, the pool, TLS and the self-signed certificate, pagination and `order by`, `returning` as `output` and triggers, column types, what T-SQL cannot run, transactions and savepoints, values, errors, cancellation by `KILL`, migrations, the `kiseri` command, known limits). Every Rust snippet and its output was run against the compose `mssql` service (2022) before it went in. The other pages touched, in both languages: the drivers and official-drivers indexes, installation, limitations (versions row and a SQL Server section), roadmap, FAQ, introduction, the three comparison pages and their index, the CLI pages (configuration with `#sql-server-over-tls`, database, embedding, index, migrations, schema), cancellation, errors, transactions (closure, dropped, manual), migrations, schema (tables, introspection), the writes page, and the custom dialect page (the new hooks). The homepage copy (`home-text/{en,id}.ts`), the root and crate READMEs, and `PRODUCT.md` name SQL Server. `releases.md` (English only) has an `Unreleased` section.
  - **Anchors.** The FAQ entry `when-do-mssql-and-other-databases-arrive` is now `when-do-clickhouse-and-other-databases-arrive`, and the isolation heading of the manual transactions page has the anchor `isolation-level-and-access-mode-postgres-mysql-and-sql-server`; the links to both were updated.
  - **Left as written.** The comparison pages' "Maturity" rows describe v0.6.0, the release on crates.io, so they do not list SQL Server until the release.

- **Phase 9 (agent docs sync and handover).**
  - **K-rows and D78 checked against the tree.** Each of K172 to K194 was read against the code it names. One row was wrong: K187 said a `money` value loses no digit, but `tiberius` hands `money` over as a float, so past 2^53 hundredths (about 90 billion) the last digits go (`decode.rs:28-31`). D78 held five picks as first written that the build changed, and each now says what was built and names its row: P5 (no client check of the 32-character name, K179), P7 (`IgnoreQuery` waits and keeps the connection, K188), P8 (the migrator's table guard asks the introspector, K180), P10 (the lock resource is the database alone, K191), and P14 (the introspector reads `sys.objects`, not `sys.tables`, K184); its adapter line gives `select schema_name() as [schema]` (K185), and P11 names the `money` limit.
  - **Other files.** `shape.md` (the compose service's grant and who uses it, the docs.rs list, the CI job and its floating `-latest` images), `rust.md` (the SQL Server traps and the process-wide TLS provider), `crates/AGENTS.md` (tokio-only, the driver list, the migration locks, the raw second statement), `rules.md` (the `rustls` provider install, owner-approved), roadmap-00002 DR-6, `index.md`, and handover-00021, which replaces handover-00020.
  - **Not changed.** The doc comments of `paginate_with_offset_fetch` and `MssqlQueryCompiler` say `order by (select null)` and leave out the `order by 1` case (K172); that is a Rust edit, so it waits for the release step.

## Test matrix

| What | How | Green |
| --- | --- | --- |
| Gates | `just verify` | 0 warnings, all green |
| Features | `cargo hack check --workspace --each-feature` | Every feature set builds |
| MSRV | `cargo +1.90.0 check --workspace --all-features` | Builds |
| SQL snapshots | Snapshot tests per dialect | Other dialects byte-identical; SQL Server covers every form it runs or refuses |
| Databases | `just test-sqlite`, `test-turso`, `test-libsql`, `test-pg`, `test-mysql`, `test-mariadb`, `test-duckdb`, `test-mssql` | Every case passes, none skipped; SQL Server on 2022 and 2025 |
| CLI | Live runs on SQL Server against a scratch database | Migrations, seeds, `sql`, `database:*` behave |
| Release builds | `cargo zigbuild` for the four targets with `mssql` | Builds, or P13 falls back to opt-in |
| Supply chain | `cargo deny check`, `cargo audit` | Clean, or each ignore approved |
| Publish | `cargo publish --workspace --dry-run --locked` | Ten crates package |
| Semver | `cargo semver-checks` | Report read; breaking items in the release notes |
| Docsite | `just docsite-build`, `check-locales.mjs`, `rumdl check .` | Green |
| Security | `security-review` over the driver, the error rewrite, and the CLI URLs | No critical or high finding open |

## Explicitly out of scope

- **SQL Server 2019 and Azure SQL Edge** (U2), and **Azure SQL Database** as a tested target. It may work, but it is not in CI.
- **Windows, Kerberos, NTLM and Entra authentication**, and **TDS 8 strict** against a server that forces it. `tds80` is compiled in, but only `encrypt=true` and `false` are tested.
- **Builders that only T-SQL has:** `top`, `output` with `into`, `fetch`, table hints, and `cross apply` as its own builder (`lateral` stays refused).
- **Upsert through `merge` from `on conflict`** (P1), and **`output .. into`** for tables with triggers.
- **Native attention cancellation.** It waits for tiberius-rs/tiberius#459.
- **Windows** as a platform, as for the other drivers (RI-7).
