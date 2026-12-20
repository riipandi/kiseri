# Agents Documentation Index

updated: 2026-12-20T12:15:00+07:00

Agent-only documentation. Start at the repo root `AGENTS.md` (workflow rules), then the core documents below.

## Core documents

| Path | Read it for |
| --- | --- |
| `/AGENTS.md` | Always-on rules: ambiguity protocol, workflow, subagents, skills, git. |
| `/crates/AGENTS.md` | Must-knows of every crate: dependency direction, SQL safety, lints, publish order. |
| `.agents/docs/index.md` | This map. |
| `.agents/docs/shape.md` | Layout, toolchain, commands and gates, CI. |
| `.agents/docs/rules.md` | Cross-area rules: where a fact lives, dependencies, comments and names, licenses, sample data, test credentials. |
| `.agents/docs/rust.md` | Rust contracts and traps: dependency direction, code rules, SQL safety, tests. |
| `.agents/docs/architecture.md` | Target shape, the "Differences with Kysely" table (K1 to K121), decision records (D1 to D75) with rejected alternatives, and the owner's decisions on the open items of plan-00002, plan-00003, and plan-00004. |

## Research

| Path | What it holds |
| --- | --- |
| `plans/plan-00018-mysql-and-mariadb.md` | awaiting-approval (2026-12-20; picks M1 to M16, P1 to P4, R1 to R5 decided): the MySQL family over four releases: v0.3.0 `kiseri-mysql` with `MysqlDialect` on `mysql_async` (tokio only, optional rustls `tls`), the write-path builders, the migrator built from nodes, a polling `GET_LOCK` lock, the CLI, RI-12 and RI-13; v0.3.1 RI-11; v0.4.0 `MariadbDialect`, flavor detection, RI-9; v0.5.0 multi-table writes, `explain`, `modify_end`. Other databases move back one target each. |
| `research/mysql.md` | The Rust MySQL crates for a Kiseri driver (2026-12-20): `mysql_async`, `mysql`, `sqlx-mysql`, `zero-mysql` compared; cancel safety, TLS, MSRV, `GET_LOCK`, MySQL versus MariaDB probed on five servers. |
| `research/kysely-mysql.md` | Kysely's MySQL dialect at `5c32a230` against Kiseri's compiler, adapter, introspector, builders, migrator, and conformance suite; MariaDB departures; decisions it raises. |
| `archive/plan-00017-turso-and-libsql-drivers.md` | done (2026-12-18; v0.2.0; picks T1 to T15 and P1 to P5 recorded as D75): v0.2.0's Turso and libSQL drivers: an embedded Turso driver on `turso =0.9.0-pre.10` (worker thread, interrupt cancel, encryption, MVCC, opt-in sync), a remote libSQL driver on `libsql =0.10.0` `remote` (own pool, a migration lock row), new `Profile` fields for their differences, CLI features, MSRV 1.90, docs in both languages. |
| `archive/plan-00016-first-release.md` | done (2026-12-18, v0.1.0 released from dd2a84d; picks R1 to R9 recorded as D74): ship v0.1.0: settle the scope (Turso and libSQL unpublished, views and CLI TLS later), run a raw statement, a Postgres example, license files and docs.rs metadata, CI and release-workflow hardening with a secrets preflight, the released wording in both languages, a release dry run, then the tag. |
| `archive/plan-00015-docsite-indonesian-locale.md` | done (2026-12-17): the docsite in English (default, URLs unchanged) and Indonesian (`/id/`) through Rspress i18n: pages in `docs/0.x/<lang>/`, theme text from `i18n.json` and `home-text`, every page translated with identical code blocks, a CI parity check; owner picks O1 (no browser redirect), O2 (Indonesian release notes link to the English page), O3 (full coverage); recorded as D73. |
| `archive/plan-00014-typed-layer.md` | done (2026-12-16, final validation green): roadmap Phase 5, the typed layer: `#[derive(Table)]` with typed column handles (`Wizard::NAME`) over the existing builders, a typed `and_where`, `New<Name>` and `<Name>Patch` for inserts and `set_from`, and `kiseri schema:generate` from the introspector; owner picks T1 to T15; recorded as K105 to K109, K111, and D72; ships in v0.1.0. |
| `archive/plan-00013-parked-roadmap-items.md` | done (2026-12-16, final validation green): the parked roadmap items RI-2 (a dropped stream emits a `cancelled` event, D22, K104) and RI-6 (Rust seeds: `Seed`, `seeds!`, `kiseri_cli::run(migrations, seeds)`, D71); picks Q1 to Q3 decided 2026-12-15, RI-7 (Windows) deferred. |
| `archive/plan-00012-surface-parity.md` | done (2026-12-16, final validation green): roadmap Phase 4, Kysely's everyday surface (aliased expressions, join callbacks, functions and windows, case, set operations, CTEs, on conflict, JSON, plugins, merge, transaction settings) in twelve phases on one pull request (#41); owner picks Q1 to Q9 decided 2026-12-15, RI-1 and RI-5 folded in; recorded as K74 to K103 and D69. |
| `archive/plan-00007-open-issue-items.md` | done (2026-12-15; phase 4 moved to plan-00008): settled the open items of issues 1, 2, and 4 (unary minus spacing, decode error text, dead SQLite worker cancel threads, `DatabaseMetadataOptions::migration_table`, hot-path timings with `just bench`); final validation green. |
| `archive/plan-00011-postgres-statement-cache-and-liveness.md` | done (2026-12-15, final validation green): a bounded prepared-statement cache per Postgres connection with a recovery for a statement the schema outgrew, the connection string's keepalive and `tcp_user_timeout` settings applied on both runtimes through `socket2` and a public `TcpOptions`, and a health check of a connection that sat idle (D68, K73); issue-00007 resolved, issue-00002's Postgres half resolved. |
| `archive/issue-00007-postgres-connection-liveness.md` | resolved: an idle pooled connection whose link died silently was handed out and its first query hung; keepalive settings from the connection string on both runtimes plus a health check before handing it out (plan-00011 phases 2 and 3). |
| `archive/plan-00008-runtime-agnostic-postgres.md` | done (2026-12-15, final validation green): `kiseri-postgres` runs on any async runtime through a public `Runtime` trait (tokio default, smol built in), `deadpool`'s core with kiseri's own manager in place of `deadpool-postgres`, a builder in place of `from_pool`, a `tls` feature, bounded timeouts, the cleanup deadline moved from plan-00007, and the conformance suite on both runtimes (D67, K73). |
| `archive/plan-00010-docsite-revamp.md` | done (2026-12-15, final validation green): docs versioned from `0.x` with a switcher, release notes on the docsite in place of `CHANGELOG.md` (deleted), a tighter docs layout with a compact/wide toggle, a redesigned landing page, and a Limitations page; owner picks decided 2026-12-15. |
| `archive/plan-00009-and-where-and-kebab-markers.md` | done (2026-12-15, final validation green): `where_`, `where_ref`, `where_expr` become `and_where`, `and_where_ref`, `and_where_expr` (no `or_where`, no alias), and SQL migration markers become `-- +kiseri-up`, `-down`, `-no-transaction`, `-statement-begin`, `-statement-end`, with old markers a parse error naming the new one; emitted SQL unchanged; owner decided 2026-12-14. |
| `research/kysely-surface-parity.md` | Kysely's surface for roadmap Phase 4 at the pinned commit: aliases, joins, CTEs, set operations, on conflict, case, functions and windows, JSON, plugins, merge; nodes, emitted SQL, dialect gaps, and the tests to port. |
| `research/kysely.md` | Kysely's layers, nodes, builders, dialects, migrator, plugins, and kysely-ctl, with file paths at a pinned commit. The porting reference. |
| `research/rust-drivers.md` | tokio-postgres, pools, rusqlite, turso and libsql, support crates, runtime features; versions and traps. |
| `research/turso.md` | The `turso` crate as a Kiseri driver (2026-12-18): 0.8.4 versus 0.9.0-pre.10, API mapping onto `Driver`, transactions, cancellation, errors, a 113-case conformance run, build and MSRV, features and their stated stability (MVCC, encryption, sync), and `COMPAT.md` on `main` walked against Kiseri's SQL. |
| `research/libsql.md` | The `libsql` crate as a remote Kiseri driver (2026-12-18): 0.10.0 `remote`, the C-build clash with rusqlite, Hrana streams and their timeouts, error mapping without extended codes, a 113-case run against a local `sqld` (106 passed, causes of the rest), CI with namespaces, and `turso_serverless` as the alternative. |
| `research/sqlx.md` | SQLx's abstractions, SQLite worker, migrations, and CLI, with a verdict per idea. |
| `research/laravel-migrations.md` | Laravel (PHP) migrator: batches, rollback modes, transactions, locking, squash, seeds; compared with Kysely, SQLx, and Laravel for Rust. |
| `research/laravel-rust-migrations.md` | Laravel for Rust's compile-time migration discovery, batches, and CLI, with a verdict per idea. |

## Ledger

| Path | What it holds |
| --- | --- |
| `roadmap/roadmap-00003-after-first-release.md` | Improvements parked after v0.1.0: RI-7 (Windows runner testing), RI-8 (views, schemas, and types), RI-9 (CLI TLS), RI-10 (Postgres value types), moved from roadmap-00001 with their IDs, and RI-11 (`stream_as` decode error holds its connection), RI-12 (release workflow hardening), RI-13 (`cargo-semver-checks`) found while releasing; all parked. |
| `archive/roadmap-00001-port-phases.md` | closed 2026-12-18: the port's phases 0 (AST and compiler) to 5 (typed layer) and RI-1 to RI-6, all landed and shipped in v0.1.0; RI-7 to RI-10 moved to roadmap-00003, Turso and libSQL to roadmap-00002 (DR-7, DR-8). |
| `roadmap/roadmap-00002-database-drivers.md` | Databases to support later, recorded before research (2026-12-16): DR-7 Turso and DR-8 libSQL (landed in plan-00017, shipping in v0.2.0), then DR-1 Neon, DR-2 DuckDB, DR-3 ClickHouse, DR-4 MariaDB, DR-5 MySQL (SQLx as the reference), DR-6 MSSQL, which stay parked until researched and picked. |
| `issues/issue-00002-execution-audit-leftovers.md` | considering: the final audit of plan-00002: three low findings fixed (`b3f3782`), a dead SQLite worker and integers in decode errors resolved (plan-00007), the Postgres cleanup deadline resolved (plan-00008 phase 4), the Postgres prepare round trip resolved (plan-00011 phase 1, D68), one item open with a trigger (the SQLite copy of values of 1 MiB and up, measured by `just bench`, numbers in the file). Open. |
| `issues/issue-00008-runner-tests-race-on-a-stale-binary.md` | open (second occurrence 2026-12-18): the `kiseri-cli` runner tests failed once on macOS ("stopped by a signal") when the example runner binary was stale, suspected race of per-process `cargo build` calls under nextest; passed on rerun; trigger: a second occurrence or one in CI. |
| `issues/issue-00009-cli-tls-connector-waits-for-libsql-hyper-1.md` | considering (2026-12-18; plan-00017 Phase 8): the CLI refuses `libsql://` and `https://` because the TLS connector that fits `libsql` 0.10.0's `hyper` 0.14 (`hyper-rustls` 0.24) brings seven advisories; the owner chose to wait for a `libsql` release on `hyper` 1 (D75, T15). |
| `handover/handover-00015-turso-and-libsql-drivers.md` | partial (plan-00017 phases 1 to 11 done on `feat/turso-and-libsql-drivers`, draft PR #64; Phase 12 and the merge are the owner's): what each phase landed per commit, the owner picks that changed the plan (the TLS connector refused for advisories, `*.localhost`, MSRV 1.90), the validation, and the traps. |
| `archive/handover-00014-first-release-prep.md` | done, superseded by handover-00015 (plan-00016 finished; v0.1.0 released 2026-12-18): what phases 1 to 7 landed per commit (scope picks as D74, the raw statement, the Postgres example, packaging, CI and the release preflight, the released wording), the ledger moves, and the traps (CI path filters skip ledger-only pushes; the preflight tests an empty secret, not a valid one). |
| `archive/handover-00013-indonesian-docsite.md` | done, superseded by handover-00014: what plan-00015 landed per commit (the English locale move, the localized theme, 75 Indonesian guide pages, the parity script, the sync rule, D73), the validation, and the traps (anchors on a cold build, theme links, the examples count). |
| `archive/handover-00012-typed-layer.md` | done, superseded by handover-00013: what plan-00014 phase 6 and the merges of #51 and #52 landed (D72 in full, T15, K111 after the K110 clash, the adapted `schema:generate` flags, the corrected conformance counts), the ledger moves, and the traps (the release notes count after a merge, K-row IDs across branches, `git grep`). |
| `archive/handover-00011-surface-parity.md` | done, superseded by handover-00012: what plan-00012 phases 10 to 12 landed (the docsite check, D69 and the accepted gaps, the final validation and the security review), the ledger moves, and the traps (the guide is still one page; merge needs Postgres 17 for three features; `just test-pg` needs `DATABASE_URL` exported). |
| `archive/handover-00010-docsite-revamp.md` | done, superseded by handover-00011: what plan-00010 landed per commit (versioned docs, release notes in place of `CHANGELOG.md`, the width toggle, the landing page, a Limitations page, the README revamp), the ledger moves, and the traps (the default version's switcher entry drops a path segment; Rspress lists h3 and h4 in the outline; `theme/` is not type-checked). |
| `archive/handover-00009-runtime-agnostic-postgres.md` | partial, superseded by handover-00010 (plan-00008 is archived and done; issue-00002 and issue-00007 stay open): what plan-00008 phases 5 to 7 landed per commit (the conformance suite on smol, the docsite and READMEs, D67, K73), the ledger moves (RI-3 and RI-4 landed, handover-00008 archived), open threads (phase 8, the final validation; issue-00002 and issue-00007; the untested live TLS handshake), and the traps (a raw client on the smol thread needs the background runtime; a runtime-gated test breaks `just hack`). |
| `archive/handover-00008-and-where-and-kebab-markers.md` | partial, superseded by handover-00009 (plan-00009 is archived and done): what plan-00009 landed per commit (phases 1 to 4: `and_where` and the kebab-case markers, K72, D8, D37), the ledger moves, and the traps (the stale-name grep matches the new names; `grep` skips hidden directories; markers are lowercase). |
| `archive/handover-00007-open-issue-items.md` | partial, superseded by handover-00008 (its open threads are settled): what plan-00007 landed per commit (phases 1 to 3 and 5 to 8; phase 4 moved to plan-00008), K70 and K71, the ledger moves, and the traps (`grep` skips hidden directories; a new public field breaks struct literals in the docs). |
| `archive/issue-00001-raw-sql-reachable-without-assert.md` | resolved: `Op::Custom(RawNode)` reached SQL text without `AssertSqlSafe` (plan-00002 phase 1, `3bbb94f`), a text immediate escaped only `'` (plan-00003 phase 1, `3567f16`), and a unary minus over a negative operand wrote `--1` (plan-00007 phase 1, K70). |
| `archive/issue-00004-migrator-table-name-edges.md` | resolved: two edges of the migrator's table name: `status()` read another schema's table (plan-00003 follow-up), and the introspector hid only the default name (plan-00007 phase 5; K71). |
| `archive/handover-00006-driver-conformance-suite.md` | done: what plan-00005 landed per commit (phases 1 to 7), D66, the 89 shared cases and the test counts before and after (102 to 22 SQLite, 63 to 32 Postgres), open threads (phase 8, the owner's final validation; issue-00005's outcome; Turso and libSQL as the first drivers written against the suite), and the trap (the Postgres cancellation cases need a pool of two and `settle()`). |
| `archive/plan-00005-driver-conformance-suite.md` | done (phase 8, the final validation, still pending): one behavior suite (execution, values, errors, transactions, streams, cancellation, schema, introspection, migrations) run against SQLite and Postgres through a `Harness` and a declared `Profile` of differences, in the `publish = false` crate `kiseri-conformance`; replaced the duplicated driver tests (D66, K69). |
| `archive/handover-00005-dialects-in-driver-crates.md` | done: what plan-00006 landed per commit (phases 1 to 7), D65 and K68, the three core items made public, the test counts before and after, open thread: phase 8 (the owner's final validation and the plan's archive), and the trap (the publish dry-run checks against the published 0.0.0). |
| `archive/plan-00006-dialects-in-driver-crates.md` | done: the SQLite and Postgres dialects (compiler, adapter, introspector) moved from `kiseri` into `kiseri-sqlite` and `kiseri-postgres` behind a default `driver` feature; `NoDriver`, `DEFAULT_MIGRATION_TABLE`, and `introspection::query` made public; supersedes D7 (D65, K68); all eight phases done, test matrix green. |
| `archive/handover-00004-cli-commands.md` | done: what plan-00004 landed per commit (phases and the review fixes), decisions D59 to D64, open threads (`rollback --to` is a check not a lock, `execute` and Rust migrations, no TLS, the PR), traps. |
| `archive/plan-00004-cli-commands.md` | done: Roadmap Phase 3, the `kiseri` CLI (config and `.env` discovery, driver dispatch, migration, database, seed, and sql commands, Rust migrations through the user binary, the library for embedding, the security-review hardening); all nine phases done, test matrix green. |
| `archive/handover-00003-schema-and-migrations.md` | done: what plan-00003 landed per commit, decisions D50 to D58, open threads (the test mutex), traps. |
| `archive/issue-00003-migration-lock-deadlocks-with-concurrent-index.md` | resolved: a migrator that waits for the Postgres advisory lock deadlocked the one running `create index concurrently`; fixed by polling `pg_try_advisory_lock`. |
| `archive/issue-00005-postgres-stream-drops-write-counts.md` | resolved: a Postgres stream of a statement without rows yielded no chunk, so its count was lost; Postgres now streams one chunk with the count, as SQLite does (found by plan-00005 phase 4). |
| `archive/issue-00006-tls-connector-trait-needs-the-runtime-feature.md` | resolved: `MakeTlsConnect` needs `tokio-postgres`'s `runtime` feature; the owner picked a `tls` feature of `kiseri-postgres` (off by default) that turns it on, and the builder's `tls(connector)` takes any `MakeTlsConnect<Socket>` (plan-00008 phase 3, Q5). |
| `archive/handover-00002-query-execution.md` | done: what plan-00002 landed per commit, decisions D38 to D49, follow-ups, traps. |
| `archive/plan-00003-schema-and-migrations.md` | done: Roadmap Phase 2 (DDL nodes and compilation, schema builders, introspectors, SQL migration files and checksums, the `Migrator` with the non-blocking Postgres lock, `migrations!`, the `derive` to `macros` rename); all nine phases done, test matrix green. |
| `archive/plan-00002-query-execution.md` | done: Roadmap Phase 1 (raw-SQL seal, driver contracts, rows and results, Value features, `FromRow` derive, SQLite and Postgres drivers, transactions, streams, cancellation, tracing); all eleven phases done, test matrix green. |
| `archive/handover-00001-query-tree-and-compiler.md` | done: what plan-00001 landed per commit, decisions D34 to D37, deferred items, open threads. |
| `archive/plan-00001-ast-and-compiler.md` | done: Roadmap Phase 0 (node tree, parsers, compilers, `Kiseri` with compile-only dialects, builders, ported SQL expectations); all eight phases done, test matrix green. |

`audit/` appears with its first file (`agent-docs` skill).

## Terms

- **Agent docs**: `.agents/docs/`, `AGENTS.md` (root and `crates/`), and the project skills in `.agents/skills/`. English, `file:line` evidence.
- **Human docs**: `README.md`, `PRODUCT.md`, `CONTRIBUTING.md`, `docsite/docs/` (the Rspress site, which holds the release notes page `0.x/en/releases.md`), and rustdoc.

## Project skills (`.agents/skills/`)

| Skill | Use it for |
| --- | --- |
| `agent-docs` | Every ledger or docs change: plans, issues, roadmap, handovers, research, index, archive, `docs/`. |
| `handoff` | Writing a handover on the owner's request. |
| `deep-audit` | Evidence-based audit of a feature or the crate set; report in `audit/`. |
| `rust-verify-harden` | The gates plus a SQL-safety, leak, deadlock, and performance pass before a Rust change claims done. |
| `rebase` | Sync the branch onto the default branch without a stash. |
| `ship` | Commit, push, PR, merge, release, and the crates.io publish. |
| `triage-issue` | Turn a GitHub issue into verified, classified work. |
