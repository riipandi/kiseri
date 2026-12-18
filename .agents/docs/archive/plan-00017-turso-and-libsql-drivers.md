---
status: done
created: 2026-12-18T11:00:47+07:00
updated: 2026-12-18T23:30:00+07:00
phases:
    - id: 1
      title: Research and decision records
      status: done
      note: rust-drivers.md revised; D1 and D2 amended and D75 records T1 to T12 and P1 to P5; research notes marked answered
    - id: 2
      title: Conformance profile for the new differences
      status: done
      note: Profile code fields are Option; temp_tables, ignore_query_finishes, migration_lock added and asserted; the SQLite introspector hides __turso_internal_ tables and kiseri_migration_lock
    - id: 3
      title: The Turso driver
      status: done
      note: TursoDriver (open and in_memory are async, builder with build only) on turso =0.9.0-pre.10; 113 of 113 cases on memory and on a file; K113 and K114; the MSRV stays 1.89 here; T10 landed in Phase 9 and its follow-up commit
    - id: 4
      title: Turso encryption and MVCC
      status: done
      note: encryption(cipher, hex_key) and mvcc(bool) on the builder; all eight ciphers round trip, bad keys fail at build, two connections write under MVCC and a clash is kind Other (K115)
    - id: 5
      title: Turso sync
      status: done
      note: feature `sync` (turso/sync + turso/tls-ring, tokio rt+time); builder sync(remote_url, auth_token) and driver.sync() -> TursoSync with push, pull, checkpoint, stats on a thread of its own with a current-thread runtime (the engine panics outside tokio); `just test-turso-sync` runs a pinned, checksum-verified tursodb v0.9.0-pre.9 (no pre.10 release); K116; pull_timeout bounds pull (30 s)
    - id: 6
      title: The libSQL driver
      status: done
      note: LibsqlDriver (connect, builder, with_database), own tokio pool, idle reset, STREAM_EXPIRED discards; 113 of 113 cases on libsql-server namespaces; K117 and K118; T13 and T14
    - id: 7
      title: The libSQL migration lock
      status: done
      note: LibsqlAdapter takes kiseri_migration_lock (K119; D24 amended); libSQL Profile migration_lock is true; tests for waiting on a held lock and taking over a two-hour-old one; the one-hour LockTimeout is untested; the security review made it a 60 second lease with fencing: a per-run owner id, a renewal at the start of every migration (`LockLost` when another run took the lock), a release that frees only its own lock, a 250 ms to 2 s jittered backoff, and waiters that read instead of write (K121); the shared table_names helper leaves the lock table out
    - id: 8
      title: The CLI on Turso and libSQL
      status: done
      note: features turso and libsql, URL dispatch, token rules, database refusals, K120; libsql:// and https:// are refused because the approved hyper-rustls 0.24 graph brings seven advisories (T15), so the TLS connector waits until `libsql` moves to `hyper` 1 (owner, 2026-12-18; issue-00009)
    - id: 9
      title: MSRV, packaging, and CI
      status: done
      note: the MSRV stayed 1.89 here and was raised to 1.90 in `ci: raise the MSRV to 1.90` (T10); publish = true, license files, docs.rs metadata, three CI jobs; cargo publish --workspace --dry-run --locked packages seven crates
    - id: 10
      title: Docsite and READMEs
      status: done
      note: Turso and libSQL pages rewritten as shipped pages in both languages; installation, drivers index, official drivers, limitations, roadmap, comparison, FAQ, introduction, and homepage copy updated; release notes under Unreleased (MSRV 1.90 breaking); Acknowledgements list in README and introduction; every snippet run against memory and file Turso and a local sqld namespace
    - id: 11
      title: Agent docs sync and ledger close
      status: done
      note: K1 to K120 and D75 current; shape.md, rust.md counts, crates/AGENTS.md, index.md, roadmap-00002 DR-7 and DR-8 landed, handover-00015; the plan was archived after Phase 12
    - id: 12
      title: Final validation
      status: done
      note: matrix green at bc3556c (verify, sqlite, pg, turso, turso-sync, libsql, hack, Rust 1.90, publish dry run of seven crates, docsite); release.yml dry run green; security review found no critical or high, and its findings landed in d9febe2 to be3e537 (CLI token rules, scanner `$`, key check, fenced lease lock, loopback compose); cargo audit keeps both deny.toml ignores (chrono via turso_core, h2 via libsql 0.10.0, no newer upstream release)
---

# Ship the Turso and libSQL drivers in v0.2.0

## Objective

v0.2.0 adds two SQLite-family databases (roadmap-00002 DR-7 and DR-8, target v0.2.0). They look alike and are not: Turso is an embedded engine in Rust (`turso` crate), libSQL here is a remote server spoken to over HTTP (`libsql` crate, `remote` only). After this plan:

- `kiseri-turso` runs Kiseri queries on an embedded Turso database (file or memory), with cancellation, transactions, streams, encryption, an MVCC mode, and an opt-in sync to Turso Cloud.
- `kiseri-libsql` runs Kiseri queries on a remote libSQL database (`libsql://` or `http(s)://` with an auth token), with its own bounded pool and a migration lock that works across processes.
- Both pass the shared conformance suite; every behavior they cannot match is a declared `Profile` field that the cases assert, never a skipped case.
- `kiseri` CLI reaches both behind Cargo features that are off by default.
- Both crates publish at v0.2.0 with license files and docs.rs metadata; the docsite (English and Indonesian) describes them as shipped.

## Current state (verified in the tree, 2026-12-18, `main` at `2b31ca9` plus PR #62)

- **Crates.** `crates/kiseri-turso` and `crates/kiseri-libsql` hold a doc comment and nothing else (`src/lib.rs:1-4` each), `publish = false` (`Cargo.toml:12`, plan-00016 R1), no dependencies, no license files.
- **Dialect.** `kiseri-sqlite` built with `default-features = false` exposes `SqliteDialect`, `SqliteQueryCompiler`, `SqliteAdapter`, and `SqliteIntrospector` with no C library (`docsite/docs/0.x/en/guide/drivers/official/turso.md:13`). The introspector hides tables with `name not like 'sqlite\_%'` only (`crates/kiseri-sqlite/src/dialect/sqlite_introspector.rs:22`).
- **Driver contract.** `Driver` and `DatabaseConnection` in `crates/kiseri/src/driver/mod.rs`; the SQLite driver's worker (one thread per connection, `channel.rs`, `oneshot.rs`, the gate and timer in `driver.rs`) is private to `kiseri-sqlite`.
- **Conformance.** `Profile` (`crates/kiseri-conformance/src/harness.rs:13-47`) has `unique_violation_code`, `primary_key_violation_code`, and `missing_table_code` as `&'static str`, and `single_connection`, `transaction_settings`, `aborts_after_error`. It has no field for temp tables, `IgnoreQuery`, or a migration lock.
- **Migrator.** No lock table (D24, K28, K45): Postgres takes an advisory lock, SQLite relies on its single connection (`crates/kiseri/src/dialect/dialect_adapter.rs:29-35`).
- **CLI.** Features `postgres` and `sqlite`, both default (`crates/kiseri-cli/Cargo.toml:28-30`); URL dispatch in `crates/kiseri-cli/src/context.rs:295`.
- **Decisions to amend.** D2 pins `turso =0.8.4` (`architecture.md:174`); D1 keeps libSQL apart from Turso because of "possibly two bundled SQLite builds" (`:168`), which research confirmed.
- **MSRV.** `rust-version = "1.89"` at the time of writing, now 1.90 (`Cargo.toml:8`), CI job `Check on Rust 1.90` (`.github/workflows/ci-rust.yml`).

Research: `research/turso.md` (a throwaway driver passed 113 of 113 cases on `turso 0.9.0-pre.10`, memory and file) and `research/libsql.md` (a throwaway driver passed 106 of 113 against a local `sqld`; the seven failures and their causes are listed there).

## Owner picks (2026-12-18)

| ID | Question | Pick |
| --- | --- | --- |
| T1 | `turso` version | `=0.9.0-pre.10`, `default-features = false`; move the pin to 0.9.0 final if it ships before v0.2.0, otherwise ship the pre-release pin and say so in the release notes. |
| T2 | Base crate for libSQL | `libsql =0.10.0`, `default-features = false`, feature `remote`; the user passes a TLS connector, as `kiseri-postgres` does. Embedded and replica modes are out: their C build clashes with rusqlite's bundled SQLite. |
| T3 | The SQLite worker code | Copied into `kiseri-turso`; no new public item in `kiseri`. |
| T4 | What the suite does with behavior a driver cannot match | A new `Profile` field per difference, asserted by its cases. |
| T5 | libSQL migration lock | A lock row in a table the libSQL adapter owns, as a 60 second lease with fencing (owner, 2026-12-18): a per-run owner id (`locked_by`), a renewal as the first statement of every migration inside its transaction (`MigrationLock`, `renew_migration_lock`, `MigrationError::LockLost`, K121), a release that frees only its own lock, and reads (not writes) while waiting. No heartbeat: sqld gives its write slot to any connection that writes once a transaction is 5 seconds old, so a heartbeat would abort a long migration. A migration longer than the lease can be taken over by a waiting run. |
| T6 | `DatabaseError::code()` without extended result codes | `None`; `kind()` still comes from the message. The `Profile` code fields become `Option<&'static str>`. |
| T7 | Scope | CLI features `turso` and `libsql` (off by default), Turso encryption, Turso sync, and the Turso features Turso calls production-ready. |
| T8 | `TransactionSettings` | Ignored by both drivers (plain `begin`), as in `kiseri-sqlite`. |
| T9 | New dependencies | Approved: `turso =0.9.0-pre.10`, `libsql =0.10.0` (`remote`), and the sync stack (`turso/sync` + `turso/tls-ring`: tokio, hyper, rustls 0.23, ring; 278 crates, `cargo audit` clean). |
| T10 | MSRV | Raised to 1.90 (`roaring` 0.11.5, a `turso` dependency, needs it; Turso declares none). Phase 9 kept 1.89 for a while (it still built, and a rust-version-aware resolve held `roaring` at 0.11.3); the owner then raised it after all (2026-12-18), because a user whose resolver ignores `rust-version` gets `roaring` 0.11.5. `Cargo.lock` holds 0.11.5. It is a breaking change in the release notes. |
| T11 | Turso features beyond the driver | MVCC as a builder option; no `experimental_*` switches (attach, materialized views, vacuum, FTS stay off). |
| T12 | Sync TLS backend | `tls-ring` only. |
| T13 | `libsql` advisory (2026-12-18) | `deny.toml` ignores RUSTSEC-2026-0258 (`h2` 0.3.27 through `libsql` 0.10.0 and `hyper` 0.14, low severity, patched only in `h2` 0.4.16); Phase 12 reviews it, and it goes when `libsql` moves to `hyper` 1. |
| T14 | `libsql` connector (2026-12-18) | One new direct dependency, `hyper` 0.14 with `client` and `tcp`, for the plain-HTTP connector; `tokio` with `rt`, `sync`, and `time`; the user brings the TLS connector (as built into the `libsql::Database` passed to `LibsqlDriver::with_database`, because the closure first picked cannot name `libsql`'s private `Remote` type). |
| T15 | The CLI's TLS connector (2026-12-18) | Approved for `kiseri-cli`'s `libsql` feature only: `hyper-rustls` 0.24 (`http1`, `tls12`, `webpki-tokio`; ring through `rustls` 0.21; embedded web roots over native roots). Not added: `cargo deny` and `cargo audit` with that graph report seven advisories (`rustls` 0.21.12, `rustls-webpki` 0.101.7, `webpki-roots` 0.25.4; D75), and the rule is to stop and ask before ignoring them. The owner chose to wait (2026-12-18): no dependency and no ignore until `libsql` moves to `hyper` 1, and the CLI refuses `libsql://` and `https://` meanwhile (`issue-00009`). |

## Open picks (all accepted as recommended, 2026-12-18)

| ID | Question | Pick |
| --- | --- | --- |
| P1 | Where the CLI reads the libSQL auth token | The URL's `authToken` query parameter (the form libSQL clients use), else `TURSO_AUTH_TOKEN` from the environment or `.env` (the Turso CLI's name). The token is masked wherever the CLI prints a URL. |
| P2 | The CLI's URL for an embedded Turso database | `turso:<path>`, `turso://<path>`, and `turso::memory:`, mirroring the `sqlite:` forms (`context.rs:295`). |
| P3 | Where the Turso internal-table filter lives | In the shared SQLite introspector: one more `name not like '\_\_turso\_internal\_%' escape '\'` clause. No SQLite database has such names, and no `pub` item changes. Rejected: a Turso introspector, which needs the filter exposed from `kiseri-sqlite`. |
| P4 | The libSQL pool size and timeouts | `LibsqlDriver::builder(url)` with `max_size` (default 4), `wait_timeout` (5 s, then `ConnectionBusy`), and `request_timeout` (30 s, enforced by the driver with the tokio timer, since `libsql` sets none); `connect(url, token)` takes the defaults. |
| P5 | The sync surface | Cargo feature `sync` on `kiseri-turso`; `TursoDriver::builder(path).sync(remote_url, auth_token)` builds a synced database, and `driver.sync()` returns a `TursoSync` handle with `push`, `pull`, `checkpoint`, and `stats`. |

## Decisions

- **Two crates, two shapes.** Turso follows the SQLite driver (one worker thread per connection, interrupt-based cancel); its engine futures need no runtime, but a statement without I/O never yields, so an inline design cannot honor `CancelStrategy` (`research/turso.md`, "Mapping"). libSQL follows the Postgres driver's pool shape on tokio, because `libsql` is tokio-only and has no pool. Rejected: one crate with features (D1 stands; the C-build clash is now confirmed).
- **Each driver rejects a second statement itself.** Both engines run the first statement and drop the rest without an error. The driver scans the text (quotes, comments, and `begin ... end` of a trigger body) and fails with the same error `kiseri-sqlite` gives. Rejected: trusting the engine.
- **Encryption.** `TursoDriverBuilder::encryption(cipher: &str, hex_key: &str)`; the cipher stays a string so a cipher Turso adds needs no release, and every error arrives at open (`research/turso.md` 9.5).
- **MVCC.** `TursoDriverBuilder::mvcc(true)` opens the file with `journal_mode = mvcc`; `begin concurrent` runs through `sql::raw`. A write-write conflict maps to a new `DatabaseErrorKind` only if Kysely has one; otherwise `Other`, with the message (checked in Phase 4).
- **libSQL connection health.** A pooled connection idle past 9 s is `reset()` before use, and a `STREAM_EXPIRED` mid-call discards it; a transaction the server ended returns `TransactionAborted`.
- **Kysely differences** get K-rows in the phase that lands them: no extended codes (T6), the second-statement check, `libsql` tokio-only, the libSQL lock table (against K28 and D24), sync and encryption (no Kysely counterpart).
- **No change to the SQL any builder emits.** The introspector filter (P3) touches only the introspection query.

## Execution rules

- Branch `feat/turso-and-libsql-drivers`, stacked on PR #62 (`docs/close-port-roadmap`) because it edits DR-7 and DR-8; one draft PR. One commit per phase with the message below, pushed to that PR.
- New public items end their doc comment with `Since v0.2.0.`; a Kysely difference gets its K-row in the same commit.
- Docs land in the commit that changes behavior, in both languages; prose goes through the `clarity` skill; `node docsite/scripts/check-locales.mjs` passes after every phase.
- Gates per phase: `just verify`; `just test-sqlite` for every phase touching a driver, the suite, or the SQLite dialect; `just test-pg` for Phase 2; the new `just test-turso` and `just test-libsql` from their phases on; `just docsite-build` and `rumdl check .` for a docs change; a live CLI run against a scratch database for Phase 8.
- Ask before: a public API beyond what this plan names, a dependency beyond T9, a change to emitted builder SQL, and anything that needs a real Turso Cloud account.

## Phases

1. **Research and decision records.**
   - **Lands.** `research/turso.md` and `research/libsql.md`; `rust-drivers.md`'s Turso section points at them and drops the claims they correct (the `=0.8.4` pin, `COMPAT.md` as the source of truth); D2 amended for T1, T2, T9, T12; D1 notes the confirmed C-build clash; a new D-row records T1 to T12 and P1 to P5.
   - **Validation.** `rumdl check .`; every claim the D-row cites resolves in the research notes.
   - _Commit: `docs: record the Turso and libSQL research and picks`._
2. **Conformance profile for the new differences.**
   - **Lands.** `Profile` code fields become `Option<&'static str>` (T6); new fields `temp_tables`, `ignore_query_finishes` (a statement keeps running after its future is dropped under `IgnoreQuery`), and `migration_lock` (two migrators serialize); the cases that depend on each assert the declared behavior. SQLite and Postgres profiles keep today's values. The SQLite introspector gains the Turso internal-table filter (P3) and hides the libSQL lock table.
   - **Validation.** `just test-sqlite` and `just test-pg` pass with no case skipped; an introspection snapshot test shows the new clause.
   - _Commit: `test(conformance): declare temp tables, IgnoreQuery, and the migration lock per driver`._
3. **The Turso driver.**
   - **Lands.** `TursoDriver` (`open(path)`, `in_memory()`, `builder(path)`), the worker copied from `kiseri-sqlite` (T3), value binding and decode for `json`, `uuid`, `jiff`, error kinds by message with `code() = None`, the second-statement check, the rollback-only `commit` check (`TransactionAborted`), interrupt-based cancel, streams; a `kiseri-conformance` harness and `just test-turso` (memory and file); the crate's README and crate doc.
   - **Validation.** `just test-turso`: every case passes on memory and on a file; a test for each turso-specific mapping (`Interrupt` to `Error::Cancelled`, constraint kinds, the second-statement error with a trigger body that must pass).
   - _Commit: `feat(turso): run Kiseri queries on an embedded Turso database`._
4. **Turso encryption and MVCC.**
   - **Lands.** `encryption(cipher, hex_key)` and `mvcc(bool)` on the builder; tests for a round trip per cipher family, a wrong key failing at open, and a concurrent write on two connections under MVCC.
   - **Validation.** `just test-turso` plus the new tests; `cargo +1.90.0 check -p kiseri-turso --all-features`.
   - _Commit: `feat(turso): open encrypted and MVCC databases`._
5. **Turso sync (P5).**
   - **Lands.** Cargo feature `sync` (forwards `turso/sync` and `turso/tls-ring`), `TursoSync` with `push`, `pull`, `checkpoint`, `stats`; a test against a local `tursodb --sync-server` started by the test recipe (the pinned release binary, checksum-verified); `cargo audit` in CI covers the feature.
   - **Validation.** `just test-turso-sync` against the local server; the default build of `kiseri-turso` still pulls no tokio (`cargo tree -e normal -i tokio -p kiseri-turso` is empty).
   - _Commit: `feat(turso): sync an embedded database with Turso Cloud`._
6. **The libSQL driver.**
   - **Lands.** `LibsqlDriver::connect(url, token)` and `builder(url)` (P4) with a TLS connector option, its own bounded pool, idle reset and `STREAM_EXPIRED` handling, `execute` versus `query` by column count, cursor streams, error kinds by message with `code() = None`, the second-statement check, cancel by discarding the connection; `LibsqlDialect` (the SQLite compiler and introspector, its own adapter); a harness against `ghcr.io/tursodatabase/libsql-server` with a namespace per case, a `compose.yaml` service, and `just test-libsql`.
   - **Validation.** `just test-libsql`: every case passes or asserts its declared `Profile` difference; a test that a connection idle past the server's limit still works.
   - _Commit: `feat(libsql): run Kiseri queries on a remote libSQL database`._
7. **The libSQL migration lock (T5).**
   - **Lands.** The libSQL adapter creates `kiseri_migration_lock` (one row), takes it with a conditional `update` polled until a timeout (`LockTimeout`, as Postgres), and releases it; a run that dies leaves a lock older than the timeout that the next run takes over. Read Kysely's migrator lock table at the pinned commit first. D-row amending D24 for libSQL.
   - **Validation.** `two_migrators_at_once` passes on libSQL; a test that a stale lock is taken over.
   - _Commit: `feat(libsql): serialize migrators with a lock row`._
8. **The CLI on Turso and libSQL (P1, P2).**
   - **Lands.** Features `turso` and `libsql` on `kiseri-cli`, off by default; URL dispatch for `turso:` and `libsql://`/`http(s)://` with the token rules of P1; `database:create`/`drop` refuse with a clear message where the backend cannot do them; the release archives and Homebrew formula build with both features on, so the shipped binary reaches every database.
   - **Validation.** A live run of `init`, `migration:run`, `migration:status`, `sql`, and `schema:generate` against a scratch Turso file under `/tmp` and against the local `sqld`; `cargo build -p kiseri-cli --no-default-features --features turso` and the same for `libsql`.
   - _Commit: `feat(cli): reach Turso and libSQL databases`._
9. **MSRV, packaging, and CI (T10).**
   - **Lands.** The MSRV stays 1.89 in this commit (see T10; the raise to 1.90, the MSRV job, `CONTRIBUTING.md`, and the README badge follow in `ci: raise the MSRV to 1.90`); `publish = true`, license files, `[package.metadata.docs.rs]` on both crates; CI jobs for `test-turso`, `test-turso-sync`, and `test-libsql`; `cargo hack` covers the new features.
   - **Validation.** `cargo +1.89.0 check --workspace --all-features --all-targets --locked`; `cargo publish --workspace --dry-run --locked` packages seven crates; the new jobs green on the PR.
   - _Commit: `ci: test Turso and libSQL and publish their crates`._
10. **Docsite and READMEs.**
    - **Lands.** `drivers/official/turso.md` and `libsql.md` rewritten as shipped pages (install, connect, features, how each differs from SQLite, known limits from `research/turso.md` 10.4 and the libSQL traps), in both languages; installation table, drivers index, limitations, roadmap page (Turso and libSQL done in v0.2.0), comparison rows, FAQ, homepage copy, CLI pages for the new URLs and features; the release-notes entries under `## Unreleased`; the crate READMEs. The Acknowledgements (`README.md` "## Acknowledgements", and the credit paragraph of `docsite/docs/0.x/en/guide/introduction.md`, the Indonesian page translated) are rewritten to the list below; the licenses were checked against the `LICENSE` files and `Cargo.toml` of each project (SQLx and SeaQuery are MIT or Apache-2.0, Laravel for Rust is MIT):

      ```markdown
      ## Acknowledgements

      Kiseri builds on ideas from these open-source projects:

      - **[Kysely](https://github.com/kysely-org/kysely)** by Sami Koskimäki and contributors (MIT): the design reference, from the query tree compiled per dialect and the builder method names to plugins, the migrator, and introspection.
      - **[SQLx](https://github.com/transact-rs/sqlx)** (MIT or Apache-2.0): the attributes of `#[derive(FromRow)]`, `AssertSqlSafe` for raw SQL, and migrations embedded at compile time.
      - **[SeaQuery](https://github.com/SeaQL/sea-query)** (MIT or Apache-2.0): `and_where` as the filter method, since `where` is a Rust keyword.
      - **[Laravel for Rust](https://github.com/laravel/rust-framework)** (MIT): namespaced CLI commands such as `migration:run`, migration batches that roll back together, and a per-migration transaction switch.
      ```

      Every Rust snippet runs.

    - **Validation.** `just docsite-build`, `rumdl check .`, `check-locales`; each new snippet run against memory Turso and the local `sqld`.

    - _Commit: `docs: document the Turso and libSQL drivers`._
11. **Agent docs sync and ledger close.**
    - **Lands.** K-rows and D-rows, `shape.md` (crates, recipes, counts), `crates/AGENTS.md`, `index.md`, roadmap-00002 DR-7 and DR-8 landed, a handover. The plan is archived in Phase 12, when the owner closes it (the owner's call, 2026-12-18).
    - _Commit: `docs: record the Turso and libSQL drivers and close plan-00017`._
12. **Final validation.**
    - **Runs.** The test matrix; `rust-verify-harden`; `security-review` over `origin/main..HEAD` (token handling in the CLI and the driver, the second-statement scanner, the encryption key path); `cargo audit`; a `workflow_dispatch` release dry run with the CLI features on. The release itself (v0.2.0) is a separate `ship` run. `deny.toml` ignores RUSTSEC-2026-0543 (`chrono`, unmaintained, pulled in by `turso_core`; owner-approved 2026-12-18): review it in the `cargo audit` run and drop the ignore if `turso` has moved off `chrono`.
    - _Commit: none if green._

## Test matrix

| What | How | Green |
| --- | --- | --- |
| Unit and snapshots | `just verify` | Introspection query, error mapping, statement scanner |
| Conformance | `just test-sqlite`, `just test-pg`, `just test-turso`, `just test-libsql` | Every case on every driver, no skips |
| Turso extras | `just test-turso-sync`, the encryption and MVCC tests | Push and pull against the local server; wrong key fails at open |
| Features | `just hack`, the CI job | Every feature of every crate builds |
| MSRV | the 1.90 job | Workspace with all features |
| Packaging | `cargo publish --workspace --dry-run --locked` | Seven crates, each with both license files |
| CLI | Live runs (Phase 8) | Both databases, both feature-only builds |
| Docs | `just docsite-build`, `rumdl check .`, `check-locales` | No dead links, both languages |
| Release | `workflow_dispatch` dry run | Four archives with the CLI features on |
| E2E | n/a | No browser app beyond the docsite build |

## Explicitly out of scope

- libSQL embedded, embedded-replica, and `libsql` `tls` modes (T2).
- Turso `experimental_*` switches: attach, materialized views, vacuum, FTS, `without_rowid`, custom types (T11).
- `turso_serverless` and Turso Database on Cloud's concurrent writes.
- A sync test against the real Turso Cloud (needs an account; listed for the owner in Phase 12).
- Windows (roadmap-00003 RI-7).

## Undo

Phases 1 to 11 are commits on one PR and revert cleanly. The MSRV raise to 1.90 (`ci: raise the MSRV to 1.90`) is the one users feel; reverting it means holding `roaring` at 0.11.3 in the lockfile, which does not help a user whose resolver ignores `rust-version`. Nothing here publishes; v0.2.0 is cut by `ship` after the merge.
