---
status: done
created: 2026-12-23T12:41:09+07:00
updated: 2026-12-23T15:10:30+07:00
releases:
    - version: v0.8.0
      scope: kiseri-postgres safe behind a transaction pooler, Neon documented and tested
      phases: 1-8
phases:
    - id: 1
      title: PgBouncer in compose, a test recipe, and CI
      status: committed (10b93d9)
      note: the temporary-table case runs with `temp_tables` off instead of being skipped, and the migration cases have a module of their own to filter on
    - id: 2
      title: The pooler setting and safe cancellation
      status: committed (c97e925)
      note: the outdated PgBouncer advice in the `statement_cache_size` rustdoc went here instead of phase 6; the TLS tests cover the handshake, the host name sent, and the refusal of a server without TLS, and leave the certificate check to `rustls` and phase 5
    - id: 3
      title: Refuse migrations through a pooler
      status: committed (db5060d)
      note: `status` takes no lock and still runs behind a pooler
    - id: 4
      title: Recover a stale statement behind a pooler
      status: committed (066f812)
      note: the number in the comment is random instead of counted, because other processes share the pooler's texts, and the pool remembers it, so a failure inside a transaction is recovered by the next one; the security review of phases 2 to 4 found no vulnerability and one data defect, filed in issue-00014 (a replaced column read under the old name)
    - id: 5
      title: The CLI on Neon URLs, and the live Neon test
      status: committed (2ca8048)
      note: the live suite passed on both endpoints of the owner's database (Postgres 18.7), and it also shows that a certificate for another name is refused; `database:reset` dropped the database before the refusal as `migration:fresh` did, so every migrating command now checks the URL before it asks or connects; a suspended compute answered `kiseri sql` in 4.3 s, against 0.6 s when awake (one measurement); `transaction_pooler` in `kiseri.toml` names any other pooler (owner, 2026-12-23), and the replaced column of issue-00014 stays documented until tokio-postgres fixes `query_typed` (owner, 2026-12-23)
    - id: 6
      title: Docsite and READMEs
      status: committed (f6aa8b5)
      note: every Rust snippet of the new pages ran, against a local Postgres and PgBouncer in place of the Neon host, and was built once with the URL as printed; the Neon page uses invented hosts; `b8e52af` also made `transaction_pooler = false` leave the choice to the host, so uncommenting the template line does not switch off the protection of a pooled Neon host
    - id: 7
      title: Agent docs sync, ledger close, handover
      status: committed (2c78877)
      note: ledger closed; issue-00014 stays live with one item waiting for a tokio-postgres release, so it is not archived
    - id: 8
      title: Final validation and release of v0.8.0
      status: done
      note: released as v0.8.0 on 2026-12-23 (PR #97 at `bfe434e`, release PR #98 at `5685d79`); `just hack` found a regression of phase 5 that `just verify` cannot see: in a CLI build without the `postgres` feature, the pooler check reported the missing driver before the `--force` guard ran; the check now returns early in such a build
---

# Ship Neon support in v0.8.0

## Objective

Kiseri runs on Neon (roadmap-00002 DR-1), on the direct endpoint and on the pooled one. Research found that this takes no new driver: Neon is Postgres, and the work is making `kiseri-postgres` safe behind a pooler in transaction mode, which Neon's pooled endpoint is. That also fixes issue-00014 for every other PgBouncer user.

The boundary: no new crate, no dependency new to the workspace, no HTTP or WebSocket driver, no change to the SQL a builder emits, and no change in behavior on a direct connection.

Neon moved ahead of ClickHouse on the owner's word (2026-12-23): Neon v0.8.0, ClickHouse v0.9.0. ClickHouse gets its own research and plan afterwards.

## Current state (verified in the tree at `9701623` and by probe, 2026-12-23)

- **No Neon code.** The docsite has a planned page in both languages.
- **Cancellation signals a remembered process.** `before_query` reads `pg_backend_pid()` once per connection and `signal_backend` later passes it to `pg_cancel_backend` or `pg_terminate_backend` (`crates/kiseri-postgres/src/driver.rs`). Behind PgBouncer this failed another client's query in 15 of 16 rounds.
- **The safe path exists.** When the pool has no spare connection, `abort` sends the protocol's cancel request through `Manager::cancel` and closes the connection. Behind PgBouncer this hit nobody else in 16 rounds.
- **The migration lock is a session lock** (`crates/kiseri-postgres/src/dialect/postgres_adapter.rs`). Behind PgBouncer two clients held it at once, and it outlived both.
- **The stale-statement recovery prepares the same text** (`run` in `driver.rs`), which PgBouncer maps to the same stale statement.
- **`PostgresAdapter` is a unit struct and `PostgresDialect` holds `Arc<dyn Driver>`,** so the adapter cannot see a driver setting. `Migrator` opens its connection from `context.driver` (`crates/kiseri/src/migration/migrator.rs:263`), so it can ask the driver.
- **The CLI already speaks TLS to Postgres,** `verify-full` and SNI included (`crates/kiseri-cli/src/tls.rs`, `context.rs:417`).
- **Ledgers.** K-rows end at K194, D-rows at D78. The workspace is at 0.7.0.

Research: `research/neon.md`.

## Approval

The owner settled N1 to N6 on 2026-12-23, deleted the `kiseri-neon` crate from crates.io, and approved phases 1 to 7. Phase 8 waits for the owner's next instruction. N1 differs from what this plan first proposed; the rest are the recommendations.

## Owner picks (2026-12-23)

| ID | Question | Pick | Rejected |
| --- | --- | --- | --- |
| N1 | Where Neon lives | In `kiseri-postgres` behind a feature `neon`, off by default. It turns on `tls`, the host rule of N2, and a built-in `rustls` connector with the Mozilla roots, so a Neon URL works without the caller writing one. No `kiseri-neon` crate (the owner deleted the placeholder on crates.io, see Decisions) and no `NeonDialect`. | The same without a feature. The feature with the host rule only, leaving the connector to the caller. A driver on `sqlx`, which Neon's Rust guide uses: a large dependency, and 0.9 needs Rust 1.94 against the MSRV of 1.90. A crate on Neon's HTTP endpoint: no interactive transactions, streams, or migrations, and no maintained Rust client. |
| N2 | How the driver learns about the pooler | A new `PostgresDriverBuilder::transaction_pooler(bool)`, available without the feature. With `neon` on and the method not called, the driver turns it on for a Neon pooled host: the first label ends in `-pooler` and the name ends in `.neon.tech`. `PostgresDriver::connect` follows the same rule. | The setting alone: a Neon user who misses it cancels strangers' queries. Always using the cancel request: every dropped query on a direct connection would cost a reconnect. Detecting any pooler: `tokio-postgres` keeps the process id of the login private, so there is nothing reliable to compare. |
| N3 | Migrations through a pooler | Refuse before any SQL, with an error that says to use the direct URL. Two public items in the core: `Driver::keeps_session(&self) -> bool`, default `true`, and `MigrationError::NoSession`. | Dropping `-pooler` from the host silently: it connects somewhere the user did not name. A transaction-level lock: Neon ends an idle transaction after 5 minutes by default, and the lock with it. A lock row like libSQL's: a second lock scheme for a setup Neon advises against. |
| N4 | A statement gone stale behind the pooler | Outside a transaction, prepare once more with a trailing SQL comment that holds a counter, which PgBouncer sees as new text, and keep that statement in the cache under the original SQL. The compiled query and what logging shows stay unchanged. Inside a transaction the error returns, as today, and the next run recovers. | Documenting it only: one `alter table` would break `select *` until the pooler's server connections turn over. An unnamed statement: it needs parameter types a new client cannot learn. |
| N5 | How it is tested | PgBouncer with Neon's published settings in compose and CI on every pull request. A live suite against Neon that runs when its URLs are set, by hand, before the release. | Neon in CI: it needs a secret, which pull requests from forks do not get, and it spends compute on every push. |
| N6 | Releasing the cancel fix | With the rest in v0.8.0. `transaction_pooler` is new API, so it belongs in a minor release, and the docs give the workaround. | A v0.7.1 first with phases 1 and 2 only. |

## Decisions

- **In pooler mode the driver** skips `pg_backend_pid()`, sends the protocol's cancel request for `CancelQuery` and `KillSession` alike, and closes the cancelled connection. `KillSession` cannot end the server session, because the client does not own one; the rustdoc says so. `IgnoreQuery` is unchanged.
- **`keeps_session` is `false` only for a Postgres driver in pooler mode.** `Migrator` checks it before it opens a connection for any operation that takes the lock. `status` stays allowed if it takes none; phase 3 confirms that in the code.
- **The `neon` feature brings TLS.** `tokio-postgres-rustls`, `rustls` (`ring`), and `webpki-roots` become optional dependencies of `kiseri-postgres`; the workspace has them for the CLI already. The connector applies to a `.neon.tech` host when the caller gave none, checks the certificate and the host name, and refuses to go on without TLS, so it is stricter than the `sslmode=require` in Neon's URLs. A connector passed to `tls(..)` wins, and any other host behaves as it does today. The crypto provider is passed in, not installed for the process, as in `crates/kiseri-cli/src/tls.rs`.
- **Without the feature** a Neon URL behaves like any Postgres URL: the caller brings a connector and, on the pooled endpoint, calls `transaction_pooler(true)`. The docs say so where they show the feature.
- **The CLI turns `neon` on** with its `postgres` feature and keeps its own connector, which reads `sslmode` and `sslrootcert`.
- **`kiseri-neon` on crates.io** was a reserved name with no code in this repository. The owner deleted it on 2026-12-23.
- **`connection()` blocks are documented, not refused:** they hold a client connection, and temporary tables and `SET` do not survive between statements. Work that needs them belongs in a transaction or on the direct endpoint.
- **Defaults stay:** 5 s connect timeout, 30 s health check. The live test measures waking a suspended compute; if it does not fit 5 s, the docs give a value.
- **Differences with Kysely** get rows from K195, each in the commit that lands it: cancellation behind a pooler, the migrator's refusal, and the statement recovery. D79 records N1 to N6.

## Execution rules

- One commit per phase with the message named below, pushed to this plan's draft pull request. The owner's go-ahead names the phases it covers. Merging, the tag, and the publish wait for the owner.
- Phases 2 to 4 change the driver or the migrator, so each runs `just test-pg` and the new `just test-pgbouncer` against real servers before its commit.
- New public items end their rustdoc with `Since v0.8.0.`
- No agent reads or prints a Neon connection string. The live suite takes it from the environment, and test output must not show it.
- The live suite creates one schema per run and drops only that one.

## Phases

1. **PgBouncer in compose, a test recipe, and CI** (`executor`). A `pgbouncer` service in `compose.yaml` in front of `pgsql`, image pinned, loopback only, `pool_mode=transaction` and `max_prepared_statements=1000`. `just test-pgbouncer` takes `PGBOUNCER_URL` for the driver under test and `DATABASE_URL` for setup and observation. It runs the conformance suite and a new `tests/transaction_pooler.rs`. A CI job runs the recipe. The suite skips the cases a pooler cannot satisfy by name, each with its reason: the temporary table in a `connection()` block, and the migration cases. Cases that phases 2 and 4 fix are listed as known failures until then. Validation: the recipe reproduces the 5 conformance failures of `research/neon.md` and nothing else. _Commit: `test(postgres): run the suite behind PgBouncer`._
2. **The pooler setting and safe cancellation** (`engineer`). `transaction_pooler`, the Neon host rule, and the cancel path. Validation: a test with the probe's sequence (A runs, B takes the server connection, A is dropped) in which B never fails, for `CancelQuery` and `KillSession`; the dropped query ends on the server; unit tests of the host rule (`ep-x-pooler.eu-central-1.aws.neon.tech` yes; the direct host, `neon.tech.example.com`, and another host with `-pooler` no); the cancellation cases pass behind PgBouncer; `just test-pg` unchanged. The `neon` feature lands here with its connector: tests that a Neon host gets it and `rustls` is absent from `cargo tree` without the feature. Undo: revert the commit, since direct mode is not touched. _Commit: `fix(postgres): cancel only the caller's query behind a transaction pooler`._
3. **Refuse migrations through a pooler** (`engineer`). `Driver::keeps_session`, `MigrationError::NoSession`, and the check in `Migrator`. Validation: every operation that takes the lock fails with `NoSession` and sends no SQL (checked with a test driver); behind PgBouncer no advisory lock is left; the migration cases of the other drivers are unchanged (`just test-sqlite`, `just test-pg`). _Commit: `feat(core): refuse to migrate through a transaction pooler`._
4. **Recover a stale statement behind a pooler** (`engineer`). N4, for `run` and for the start of a stream. The comment goes on its own line, so SQL that ends in a `--` comment still works. Validation: `select *` after another session's `alter table` succeeds on the first call, from a client that knew the statement and from a new one, with the cache at 100 and at 0; inside a transaction the error returns once and the next run works; direct mode still passes `tests/statement_cache.rs`. `security-review` covers phases 2 to 4. _Commit: `fix(postgres): recover from a changed schema behind a transaction pooler`._
5. **The CLI on Neon URLs, and the live Neon test** (`executor`). The CLI inherits the host rule; its error for a migration on a pooled URL names the direct URL as the way out and shows no credentials. `migration:fresh` drops every table before it asks the migrator (`crates/kiseri-cli/src/migration/mod.rs`, `MigrationCommand::Fresh`), so it has to check `keeps_session` first, or a pooled URL loses its tables and gets the refusal afterwards. A live suite, ignored unless both Neon URLs are set, with `just test-neon`: TLS with `verify-full` and `channel_binding=require`, queries, a transaction, a stream, and a cancel on both endpoints, migrations on the direct one and their refusal on the pooled one. Waking a suspended compute is measured by hand. Validation: CLI tests against PgBouncer; `just test-neon` with the two database URLs of the owner's `.env.neon` (`DATABASE_URL`, `DATABASE_URL_UNPOOLED`), whose use the owner allowed for this phase and not before. The recipe reads those two and nothing else in the file. _Commit: `test: check Neon's direct and pooled endpoints`._
6. **Docsite and READMEs** (`executor`, with the `clarity` skill), in both languages. The Neon page becomes a guide: the `neon` feature, which endpoint for what, TLS with and without the feature, migrations on the direct URL, suspended computes, limits. The Postgres page gains a section on poolers and loses the advice to set `statement_cache_size(0)` for PgBouncer, as does the rustdoc at `builder.rs:108`. Also the cancellation, migrations, limitations, FAQ, roadmap, driver index, and comparison pages, the release notes under `## Unreleased`, `PRODUCT.md`, and the READMEs. Validation: every Rust snippet runs; `check-locales.mjs` and `just docsite-build` pass. _Commit: `docs(docsite): document Neon and transaction poolers`._
7. **Agent docs sync, ledger close, handover** (`executor`). D79, K-rows checked against the code, `rust.md`, `crates/AGENTS.md`, `shape.md` (commands, CI), DR-1 to landed, issue-00014 resolved and archived, `index.md`, the handover. Validation: the index matches the tree. _Commit: `docs: record Neon support`._
8. **Final validation and release of v0.8.0.** The matrix below, then the release through `ship` on the owner's word.

## Test matrix

| What | How | Green |
| --- | --- | --- |
| Gate | `just verify`, `just hack` (covers `neon` on its own) | all pass |
| Postgres, direct | `just test-pg` on 17, 18, 19 (CI) | no change from `main` |
| Postgres, pooled | `just test-pgbouncer` | passes with only the two documented skip groups |
| Neon | `just test-neon`, both endpoints | all pass, or each failure recorded with the owner's decision |
| Other drivers (`Driver` gains a method) | their suites in CI | all pass |
| CLI | `kiseri` migrate and `sql` on PgBouncer and direct, scratch database | the refusal, then success |
| API and MSRV | `cargo semver-checks`, the Rust 1.90 job | additions only |
| Docsite | `check-locales.mjs`, `just docsite-build` | pass |
| E2E | n/a: no user interface | |

## Out of scope

- **Neon over HTTP or WebSocket, and edge runtimes.** Opens when a maintained Rust client exists and a user needs a runtime without TCP.
- **Neon's management API** (branches, projects). Not a query builder's job.
- **Retrying queries when a compute suspends.** The pool replaces closed connections; retrying a write is the application's decision.
- **ClickHouse.** v0.9.0, with its own research and plan.
