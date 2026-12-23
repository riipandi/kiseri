---
status: done
created: 2026-12-22T21:47:17+07:00
plan: plan-00020-mssql-driver
---

# Handover: the SQL Server driver, ready for v0.7.0

## Outcome

Plan-00020 phases 1 to 9 are done on `feat/mssql-driver` (draft PR #89). Phase 10, the final validation and the release, waits for the owner's word. `main` and the workspace still report version 0.6.0: the bump to 0.7.0, `## Unreleased` of `docsite/docs/0.x/en/releases.md` becoming `## v0.7.0`, the tag, and the publish belong to the release step (`ship`; `.agents/skills/ship/references/release.md`). The plan stays in `plans/` and moves to `archive/` after the release, in a docs PR, as plan-00019 did.

## What shipped

- **Phase 1** (`b6cce16`, after the plan in `95df6c9`): the two research files, D78 with U1 to U4 and P1 to P15, the `aws-lc-sys` exception for `kiseri-mssql`, and the compose `mssql` service.
- **Phase 2** (`cd3a619`, `feat(core): add hooks and refusals for SQL Server`): nine default-keeping compiler hooks, `DialectAdapter::supports_create_if_not_exists` and `savepoint_statements`, `SavepointCommand`, `Clause::CreateTableIfNotExists`, and six column types on the allow-list. K172 to K180. The other dialects' snapshots did not move.
- **Phase 3** (`1db035a`, with the `order by 1` fix in `2e638c2`): `kiseri-mssql` with `MssqlDialect`, `MssqlQueryCompiler`, `MssqlAdapter`, and `MssqlIntrospector`. K181 to K185.
- **Phase 4** (`fa5c0a8`): `MssqlDriver` and `MssqlDriverBuilder` on `tiberius =0.13.0`: a task per statement through `sp_executesql`, cancellation by `KILL`, transactions with an explicit isolation level, savepoints, errors, values, and the `sp_getapplock` migration lock. K186 to K192.
- **Phase 5** (`e2fa78d`): the conformance suite on SQL Server (`just test-mssql`, 119 cases and 24 driver tests) and the `SQL Server integration` CI job on 2022 and 2025. Seven new `Profile` fields. K193.
- **Phase 6** (`fb6ce49`): `mssql://` in the CLI, `database:create`, `drop`, and `reset`, and `migration:fresh` with the foreign keys dropped first. K194.
- **Between phases 6 and 7** (`f18c007`, `fix(mysql): install a default rustls provider when a URL asks for TLS`): see the provider below.
- **Phase 7** (`9faae25`, `chore(mssql): package kiseri-mssql for publishing`): the README, the MSRV job, and `mssql` as a default feature of `kiseri-cli`.
- **Phase 8** (`56ae909` and `efefb19`): the SQL Server page in both languages, every page that lists databases, the READMEs, `PRODUCT.md`, the homepage text, and `## Unreleased`.
- **Phase 9** (this commit, `docs: record the SQL Server release in the ledger`): the K-rows and D78 checked against the code, `shape.md`, `rust.md`, `crates/AGENTS.md`, `rules.md`, roadmap-00002 DR-6 landed, `index.md`, issue-00013, and this handover.

## Deviations from the plan

Each is in the plan's "Phase notes" with its K-row; the ones a reader will trip over:

- **No `driver` feature in phase 3.** The feature arrived with the driver in phase 4, with `json`, `uuid`, and `jiff`.
- **The migrator's table guard** asks the introspector for its table and creates it without `if not exists`, behind `supports_create_if_not_exists`, not through `if object_id(..) is null` (P8; K180).
- **No client check of the savepoint name length** (P5; K179). The server answers error 103.
- **No TLS methods on the builder**, because `tiberius` panics when `trust_cert` and `trust_cert_ca_bundle` are both set (K192).
- **The migration lock's resource is the database alone**, since the adapter cannot see the migration table's name (P10; K191).
- **`order by 1`** replaces `order by (select null)` for a limited set operation or `select distinct`, where the server answers errors 104 and 145. The owner picked it (U3, amended).
- **`mssql` is a default feature of `kiseri-cli`** (P13), after all four release targets built with `aws-lc-sys`.
- **`kiseri-mysql` installs `ring` as the process-wide `rustls` provider** when a URL asks for TLS and none is installed. `mysql_async` has no option for a provider and rustls 0.23.49 panics when both `ring` and `aws-lc-rs` are linked, as they are once `kiseri-mssql` is in the same build. The owner approved the dependency and the global side effect (`rules.md`); an application's own `install_default` wins, and the CLI's `crypto_provider` test holds the rule.
- **One K-row was wrong and is corrected:** K187 said `money` loses no digit; `tiberius` reads it as a float, so past about 90 billion the last digits go. D78's P5, P7, P8, P10, P11, and P14 and its adapter line now say what the build does.

## Known limits

- **SQL Server 2019 is not supported** (U2): no `is distinct from`, `greatest`, `least`, or `json_object`. It is not in CI, and its mainstream support ended on 2025-03-01.
- **A null `Value` is `nvarchar(4000)`,** which converts to every column type but `binary`, `varbinary`, and `image` (error 257). `cast(null as varbinary(max))` is the way (K186).
- **Raw SQL may hold a second statement.** T-SQL separates statements by keyword as well as `;`, so no scan is exact. `sql::raw` is trusted text, and the profile says `rejects_second_statement: false` (P3, K193).
- **`KILL` needs `ALTER ANY CONNECTION`.** Without it the cancelled connection is still closed, and the server ends the statement when it next writes to the socket (K188). Compose grants it to the `kiseri` login; the no-permission path was not run, because it needs a second login.
- **A failed `database:drop` leaves the database in single-user mode** (K194). The next `database:drop` clears it; the CLI attempts no cleanup.
- **The CI images float.** The jobs use `mssql/server:2022-latest` and `2025-latest`, so a green run can turn red when Microsoft moves a tag. Pin a cumulative update tag if that happens.
- **Forms the server refuses have no `Clause`:** `set` and `drop` of `not null` and `default`, `rename column`, `rename to`, `then do nothing` in a merge, and a generated column without `stored`. They reach the server and come back as its syntax error (K178, K183). The owner chose to wait for a real report.
- **A table with an enabled trigger rejects `output`** (error 334), so `returning` fails on it (K173).
- **`database:create` and `drop` use `master`;** the maintenance database is not configurable.
- **Not run:** the `dist` profile build (thin LTO), a `release.yml` run from the branch, a Docker build, and `cargo publish --workspace --dry-run` with verification. The verify build takes `kiseri` 0.6.0 from crates.io, which has none of the new hooks, so it passes only once the workspace is at 0.7.0 (checked for `kiseri-macros`, `kiseri`, and `kiseri-mssql` in a scratch worktree).

## The flaky case

`ignore_query_lets_the_statement_finish` (`crates/kiseri-conformance/src/cases/stream.rs`) polls for 10 s for a slow statement to commit, and a slow runner can need longer. It is filed as issue-00013 with a trigger; the SQL Server statement is the heaviest of the profiles.

## Validation

| Check | Result |
| --- | --- |
| CI on PR #89 at `efefb19` | every job green: build, lint, tests, the feature matrix, the MSRV job, `DuckDB integration`, Turso and libSQL, Postgres 17 to 19, MySQL 8.4 and 9.7, MariaDB 10.11, 11.4, and 11.8, and `SQL Server integration` on 2022 and 2025; `Public API changes` reports and does not block, and its summary was not read for this handover |
| Local, phases 5 and 6 | `just test-mssql` passes on 2022 (RTM-CU28) and 2025 (RTM-CU11), with no case skipped; the other seven database suites still pass |
| Release builds | `kiseri-cli --features turso,libsql,mssql` builds for the four release targets; the aarch64 Linux binary read `select @@version` over TLS |
| Supply chain | `cargo deny check` clean with no change to `deny.toml`; `cargo publish --workspace --dry-run --locked` packages ten crates (with `--no-verify`) |
| Docsite | the `Docsite` and `CI - Markdown` workflows are green on `efefb19`; every Rust snippet of the SQL Server page ran against 2022 before it went in |
| Security review | not recorded: the plan gates phases 4 and 6 on `security-review`, but no commit or phase note says it ran, so it belongs to phase 10's matrix |

## State of the tree

The tree carries every phase but the release, and the working tree is clean. Phase 10's matrix (`just verify`, the eight database suites, the feature, MSRV, supply-chain, and publish checks, `cargo semver-checks`, and the docsite) runs on the owner's word. The root `Cargo.toml` and the install snippets still say 0.6; the release commit moves them.

## What stays open

- **The v0.7.0 release (phase 10),** which includes the `security-review` of the driver, the error rewrite, and the CLI URLs, then plan-00020 to `archive/` and this handover's plan row in the index.
- **issue-00013** (the 10 s deadline), **issue-00012** (the DuckDB linker warnings on macOS), **issue-00008**, **issue-00009**, and **issue-00011**, unchanged.
- **Two rustdoc lines to fix in a code commit:** the docs of `DefaultQueryCompiler::paginate_with_offset_fetch` and `MssqlQueryCompiler` name `order by (select null)` and leave out the `order by 1` case of K172.
- **Not built, on purpose:** `top`, `fetch`, and `output .. into` builders, upsert through `merge`, Windows, Kerberos, NTLM, and Entra authentication, TDS 8 strict against a server that forces it, native attention cancellation (it waits for tiberius-rs/tiberius#459), and Azure SQL as a tested target.
