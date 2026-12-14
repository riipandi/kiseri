---
status: done
created: 2026-12-14T20:52:55+07:00
updated: 2026-12-15T02:49:53+07:00
phases:
    - id: 1
      title: The Runtime trait with tokio and smol implementations
      status: done
      note: "2026-12-15T01:57:30+07:00: the Runtime trait, Socket, TokioRuntime (a captured Handle, keepalive on, nodelay), SmolRuntime (async-io and async-net, a thread per spawned task driven by async_io::block_on, no executor crate; the socket adapter polls readiness through Async and std Read/Write, so no futures-io), features runtime-tokio (default) and runtime-smol; one shared check (tcp, refused connection, unix, spawn, sleep) runs on each runtime; just verify and just hack green"
    - id: 2
      title: Connections and the pool without deadpool-postgres
      status: done
      note: "2026-12-15T02:12:51+07:00: Manager (hosts, ports, hostaddr, load_balance_hosts, target_session_attrs, connect_timeout on Runtime::sleep, connect_raw, Connection spawned through the runtime, the raw cancel on the address that answered), the wait timeout on Runtime::sleep, spawn_cleanup on the stored runtime with a Held guard; deadpool-postgres and tokio-postgres's runtime feature removed; recycle was RecyclingMethod::Fast and still only checks is_closed; from_pool now takes Pool<Manager> (temporary, phase 3 removes it); cargo tree (no dev) shows tokio with io-util and sync only; just verify, hack, test-sqlite and test-pg x3 green; blocked finding: MakeTlsConnect needs tokio-postgres's runtime feature, so the driver has no TLS until issue-00006 is decided"
    - id: 3
      title: The driver builder replaces from_pool
      status: done
      note: "2026-12-15T02:30:11+07:00: PostgresDriver::builder(url) and PostgresDriverBuilder (max_size, wait_timeout, connect_timeout, tls under the new tls feature, runtime, build); connect(url) is builder(url).runtime(TokioRuntime::new()).build() under runtime-tokio; build without a runtime, with a zero max_size, or with a bad URL is Error::Driver, not a panic; from_pool removed, Manager, Pool, PooledClient and ConnectError are pub(crate); the TLS connector sits behind a private Connect trait (one place where Socket meets the connector's types), is asked for the host of the settings and not the hostaddr, and also secures the fallback cancel request; the integration tests read the pool from pg_stat_activity (Fixture::backend_states, application_name = the schema); tests: the builder accepts a TLS connector (NoTls), a recording connector sees the host name over a live connection; the live TLS handshake is NOT tested, the test container has no TLS server; K73; issue-00006 resolved (Q5), issue-00007 filed (liveness); live CLI run, security-review, just verify, hack, test-sqlite, test-pg x3 green"
    - id: 4
      title: A deadline for cleanup tasks
      status: done
      note: "2026-12-15T02:15:23+07:00: ran before phase 3 (phase 3 waits on issue-00006 and phase 4 does not need the builder), so phase 3 runs after phase 4; spawn_cleanup races the whole cleanup task against a 30 s CLEANUP_DEADLINE (500 ms under cfg(test)) through Runtime::sleep and the stored runtime, expiry drops the task and Held closes the client, the control connection of a cancel is held too; test: a TCP proxy that stops forwarding on command, a pool of one, an open transaction dropped, the client held before the deadline and gone within it, the next checkout a fresh working connection, on tokio and on smol (fails with the deadline removed); just verify, hack, test-sqlite, test-pg x3 green; issue-00002's cleanup item resolved"
    - id: 5
      title: The conformance suite on smol
      status: done
      note: "2026-12-15T02:40:25+07:00: tests/conformance.rs holds one harness per runtime in the modules tokio_runtime (current-thread tokio, TokioRuntime) and smol_runtime (async_io::block_on, SmolRuntime), each behind its runtime feature, so the macro's conformance module does not collide and no macro change was needed; the shared fixture opens its raw clients on the current tokio runtime or, when none runs (smol), on a background current-thread runtime of the test binary; every case passes on both: 180 tests (90 per runtime) green, test-pg x3 417 passed each; just test-pg already runs both because it passes --all-features, so the recipe is unchanged (its doc line says so), and CI's Postgres job runs the same command, so it needed no new job (a comment says so); the tests of driver.rs are gated on a runtime feature, which removed 12 dead-code warnings from the driver-only hack run; just verify and hack green"
    - id: 6
      title: Docsite sync
      status: done
      note: "2026-12-15T02:44:00+07:00: drivers.md (the runtime choice, the builder table and its bounded timeouts, a sketch of another runtime, TLS through the tls feature with a connector crate and the sslmode=prefer caveat), installation.md (the runtime-tokio, runtime-smol, and tls features), introduction, running-queries, transactions and cancellation prose, the Async rows of the four comparison pages and raw-sql, both READMEs, CHANGELOG (new lines, line 28 and the driver-feature line rewritten); PRODUCT.md said nothing to change; the snippets ran in a scratch crate outside the repo against the real database (connect, the builder on tokio, smol on async_io::block_on, a Runtime of its own on tokio types, the native-tls builder; sslmode=require fails against the local server, prefer goes on in the clear), then the crate was deleted; the live TLS handshake is still untested (no TLS server); just docsite-build, rumdl check ., just verify green"
    - id: 7
      title: Agent docs sync, ledger close, handover
      status: done
      note: "2026-12-15T02:45:33+07:00: D67 (supersedes D2's Postgres and runtime clauses and D46's pool clauses; records P1 to P7, Q5, Q6, and the rejected options), D2 and D46 marked and fixed in place, the other deadpool-postgres and from_pool mentions fixed (target shape, D65, the CLI driver-features record, K73's reference), rust-drivers.md verdicts (deadpool-postgres dropped, deadpool core adopted), rust.md, crates/AGENTS.md, shape.md, the index rows and counts (D1 to D67, K1 to K73), roadmap RI-3 and RI-4 landed, handover-00009 written and handover-00008 archived; the stale grep leaves only history lines that describe the replacement; rumdl check . green"
    - id: 8
      title: Final validation
      status: done
      note: "`just verify` (735 tests), `just test-sqlite`, `just test-pg` three runs (90 conformance cases on smol, the same on tokio), `just hack`, `cargo package --workspace` green; the smol build without `tls` has tokio with `io-util`, `sync`, `bytes`, `default` only; the CLI live run was done in phase 3; `rust.md` lines on TLS and decode errors brought up to date"
---

# Run the Postgres driver on any async runtime

## Objective

kiseri says it is runtime-agnostic, and today that is true for `kiseri` and `kiseri-sqlite` only: `kiseri-postgres` needs a tokio runtime. This plan removes that need. The driver gets every runtime service it uses (spawning a task, sleeping, opening a socket) from a `Runtime` value the user picks. Implementations for tokio (the default) and smol ship with the crate, and any other runtime can implement the trait. The pool keeps `deadpool`'s core, which needs no runtime, in place of `deadpool-postgres`, which calls `tokio::spawn`. A builder replaces `from_pool`, so no third-party pool type stays in the public API. The cleanup deadline that plan-00007 had planned with `tokio::time` lands here instead, through the trait.

## Current state (verified in the tree, 2026-12-14)

- **D2 ties Postgres to tokio.** "`kiseri-postgres` requires tokio: every maintained Postgres pool does" (`architecture.md`, D2). The dependencies are `tokio-postgres` (`default-features = false`, `runtime`), `deadpool-postgres` (`rt_tokio_1`), and `tokio` (`macros`, `rt`) (`Cargo.toml:41-44`).
- **Where tokio is used.**
  - `deadpool-postgres` 0.15.0 spawns each connection's task with `tokio::spawn` (`lib.rs:37`, `:221`) and spawns in its statement cache (`statement_cache.rs:378`, `:411`, `:527`).
  - `PostgresDriver::connect` builds the pool with `Runtime::Tokio1` for its timeouts (`crates/kiseri-postgres/src/driver.rs:104-116`).
  - `spawn_cleanup` uses `tokio::runtime::Handle::try_current()`, and it discards the client when no runtime is current (`driver.rs:179-189`).
  - The fallback cancel calls `cancel_query(NoTls)`, which needs `tokio-postgres`'s `runtime` feature (`driver.rs:237`).
- **The pieces that do not need a runtime.**
  - `deadpool` 0.13.1 (core) depends on `tokio` with `sync` only, plus `deadpool-runtime`, which needs a runtime only for timeouts (its `Runtime` enum has `Tokio1` and `AsyncStd1`, the latter deprecated). Both are already in `Cargo.lock` through `deadpool-postgres`.
  - `tokio-postgres` 0.7.19 depends on `tokio` with `io-util` only. Without the `runtime` feature, `Config::connect_raw(stream, tls)` takes any stream implementing tokio's `AsyncRead` and `AsyncWrite`, and `Connection` is a plain future (`research/rust-drivers.md`, the "Without tokio's runtime" row). `CancelToken::cancel_query_raw(stream, tls)` cancels without that feature.
  - The `tokio` crate stays in the dependency tree for these traits and for `sync`, but no tokio runtime is needed.
- **Public API that names deadpool.** `PostgresDriver::from_pool(deadpool_postgres::Pool)` (`driver.rs:121`), the TLS advice in `connect`'s rustdoc (`driver.rs:100`), and a re-export or references in `crates/kiseri-postgres/src/lib.rs`, `README.md`, `docsite/docs/guide/drivers.md`, `installation.md`, and the comparison pages.
- **Users of the driver in the tree.** The CLI (`crates/kiseri-cli`, on tokio), the Postgres tests and conformance harness (`crates/kiseri-postgres/tests/`), and the docsite snippets. The examples are SQLite only.
- **Kysely.** `PostgresDialect` takes a `pool` (a `pg.Pool` or a factory) and a `cursor` class; JavaScript has a single event loop, so it has no runtime choice. The builder is a deliberate difference from that config and gets a K-row.

## Decisions

- **P1: a public `Runtime` trait in `kiseri-postgres`.** It is object safe and held as `Arc<dyn Runtime>`. It has four methods:
  - `spawn(BoxFuture<'static, ()>)`;
  - `sleep(Duration) -> BoxFuture<'static, ()>`;
  - `connect_tcp(host, port) -> BoxFuture<io::Result<Socket>>`;
  - `connect_unix(path) -> BoxFuture<io::Result<Socket>>`, which returns an `Unsupported` error where the platform has no Unix sockets.

  `Socket` is a boxed stream implementing tokio's `AsyncRead`/`AsyncWrite`, which `tokio-postgres` requires. The smol implementation adapts its `futures-io` stream with a small wrapper written in the crate. Owner pick Q1.

- **P2: two implementations behind features.**
  - `TokioRuntime`, under `runtime-tokio`, which is on by default. It captures a tokio `Handle` when it is built, so cleanup after a drop outside the runtime still spawns instead of discarding the client.
  - `SmolRuntime`, under `runtime-smol`. It uses `async-io` 2.6 and `async-net` 2.0 (new dependencies, owner-approved as Q1) and spawns on a caller-supplied `Arc<async_executor::Executor>`, or on a detached thread executor; the executor picks whichever needs no extra crate.

  The features are additive. With both on, the user picks one in the builder, and `connect(url)` uses tokio. With neither on, `connect` does not exist and the builder requires `.runtime(...)`.

- **P3: the pool is `deadpool`'s core with kiseri's own `Manager`.**
  - `create` resolves the configured hosts in order, connects through `Runtime::connect_tcp` (or `connect_unix` for a socket directory), applies `connect_timeout` by racing against `Runtime::sleep`, negotiates TLS through the caller's connector, calls `connect_raw`, and spawns the `Connection` future through `Runtime::spawn`.
  - `recycle` checks `is_closed` and runs no query, as the pool does today with its default `RecyclingMethod::Fast`; this must be verified against the current code before it is changed.
  - The pool's wait timeout races `Pool::get` against `Runtime::sleep`, so `deadpool-runtime`'s enum is not needed.
  - `deadpool` becomes a direct dependency and `deadpool-postgres` is removed (owner pick Q2). Its statement cache goes too; the driver prepares per query (D46), so nothing used it.

- **P4: a builder replaces `from_pool`** (owner pick Q3).
  - `PostgresDriver::builder(url) -> PostgresDriverBuilder` has these settings:
    - `max_size`;
    - `wait_timeout`;
    - `connect_timeout`;
    - `tls(connector)`, behind the `tls` feature (off by default; owner pick Q5), where the connector implements `tokio_postgres::tls::MakeTlsConnect<Socket>`, so `tokio-postgres-rustls` and `postgres-native-tls` fit;
    - `runtime(impl Runtime)`;
    - `build() -> Result<PostgresDriver>`.
  - `connect(url)` stays as the shortcut: the default settings it has today, no TLS, and `TokioRuntime`.
  - `from_pool` is removed with no shim, since kiseri is unreleased. Every new item ends with `Since v0.1.0.`

- **P5: cleanup gets a deadline through `Runtime::sleep`.** This moves P4 of plan-00007 here (owner pick Q4).
  - `settle` and `abort` race a private 30 s constant. On expiry the client is discarded, never returned to the pool.
  - The test stalls a connection through a local TCP proxy that stops forwarding; under `cfg(test)` the deadline is shortened.
  - `spawn_cleanup` uses the stored runtime instead of `Handle::try_current`.

- **P6: the fallback cancel runs without the `runtime` feature.** It opens a socket through `Runtime::connect_tcp` and calls `cancel_query_raw`. The `runtime` feature of `tokio-postgres` is turned off.

- **P7: the same behavior on every runtime.** The Postgres conformance harness runs the whole suite on tokio and again on smol, with a second harness in the same test file, so both runtimes meet one contract. The CLI stays on tokio (D2's CLI clause is unchanged).

- **Kysely differences.** Add a K-row for the builder against Kysely's `PostgresDialectConfig` (`pool`, `cursor`, `onCreateConnection`, `onReserveConnection`). Kysely has no counterpart to the `Runtime` trait, so that difference is noted in the same row. D2 is superseded by a new D entry that records P1 to P7 and the rejected options (below).

## Owner picks (decided 2026-12-14)

- **Q1:** a public `Runtime` trait with tokio and smol implementations behind features. Rejected: the trait with tokio alone (smol users would write their own adapter); cargo features without a trait (no runtime outside the list).
- **Q2:** `deadpool`'s core with kiseri's own `Manager`. Rejected: a pool written from scratch (about 200 to 300 lines to maintain).
- **Q3:** a builder. Rejected: exposing `deadpool::managed::Pool<Manager>` (deadpool's version would become part of kiseri's public API).
- **Q4:** plan-00007's cleanup deadline moves here, built on `Runtime::sleep`. Rejected: tokio's `time` now and a rework later.
- **Q5 (2026-12-15, issue-00006):** a `tls` feature on `kiseri-postgres`, off by default, turns on `tokio-postgres/runtime`, and `PostgresDriverBuilder::tls(connector)` takes any `C: MakeTlsConnect<Socket>`. Builds without `tls` keep `tokio` at `io-util` and `sync`; connector crates such as `postgres-native-tls` turn `tokio-postgres/runtime` on themselves, so they fit as they are. Rejected: a kiseri-owned connector trait (no connector crate fits as it is) and `runtime` on for every build (the no-tokio-runtime promise would shrink to "no tokio `rt`").

## Approval

The owner approved phases 1 to 4 on 2026-12-15, and phases 5 to 8 the same day (2026-12-15), with this pick:

- **Q6:** `wait_timeout` and `connect_timeout` stay a bounded `Duration` with a default of 5 s. Rejected: an unbounded wait (`Option<Duration>`, or a zero that means no limit). A wait always has a timeout, so a stuck pool fails its callers instead of hanging them. K73 and the builder's rustdoc say so.

## Execution rules

- One atomic commit per phase, with the message its heading names, pushed to this plan's draft pull request. The owner's go-ahead names the phases it covers.
- **Dependencies:** `async-io` and `async-net` are added (Q1), `deadpool` becomes direct (Q2), and `deadpool-postgres` is removed. Nothing else is added: if the smol executor or the stream adapter seems to need another crate, stop and ask.
- **No tokio runtime in a smol build.** After phase 2, and without the `tls` feature, `cargo tree -p kiseri-postgres --no-default-features --features driver,runtime-smol -e features` shows `tokio` with only `io-util` and `sync`, and no `rt`, `net`, or `time`.
- **Validation:** `just verify` and `just test-pg` (three runs) before each phase commit from phase 2 on; `just hack` for phases 1, 2, 3, and 5; a live CLI run against Postgres in phase 3.
- **Security review:** phase 2 or 3 changes how a connection string and TLS are handled, so `security-review` runs on it before its commit.

## Phases

1. **The Runtime trait with tokio and smol implementations.** P1 and P2: the trait, `Socket` with the stream adapter, `TokioRuntime`, `SmolRuntime`, and the features. Unit tests open a socket to a local listener on each runtime and check that `spawn` and `sleep` run. The driver does not use the trait yet. _Commit: `feat(postgres): a runtime trait with tokio and smol implementations`._
2. **Connections and the pool without deadpool-postgres.** P3 and P6: the `Manager`, the wait timeout on `Runtime::sleep`, `connect_raw`, the spawned `Connection`, the raw cancel, and `spawn_cleanup` on the stored runtime. `connect(url)` keeps its behavior on tokio. Swap the dependencies, and run the `cargo tree` check above. The whole Postgres suite stays green on tokio. _Commit: `refactor(postgres): pool connections through deadpool's core and the runtime trait`._
3. **The driver builder replaces from_pool.** P4: `PostgresDriver::builder` and `PostgresDriverBuilder` (with the `tls` feature, Q5); remove `from_pool` and make `Manager`, `Pool`, `PooledClient`, and `ConnectError` private; update the CLI, the tests, the harness, and `lib.rs`'s re-exports. Add a TLS test that builds with a connector type and confirms the builder accepts it; running a live TLS handshake needs a TLS server, which the test container does not have, so record that gap in the phase note. Do a live CLI run. _Commit: `feat(postgres): build the driver with a builder instead of a deadpool pool`._
4. **A deadline for cleanup tasks.** P5 with the stalled-connection test on both runtimes. _Commit: `fix(postgres): give cleanup tasks a deadline`._
5. **The conformance suite on smol.** P7: a second Postgres harness on `SmolRuntime`, driven by `async_io::block_on`; add a `just test-pg` step or recipe that runs both, and add the CI job if it does not already run them. Every case passes on both runtimes. _Commit: `test(postgres): run the conformance suite on smol`._
6. **Docsite sync.** Update `drivers.md` (runtime choice, the builder, TLS through the builder), `installation.md` (the features), the comparison pages (the "Async and runtime" rows), the README (drop "the Postgres driver runs on tokio for now"), `crates/kiseri-postgres/README.md`, and `PRODUCT.md` if it says otherwise. Add CHANGELOG `[Unreleased]` lines. Run every changed snippet. Validation: `just docsite-build`, `rumdl check`. _Commit: `docs: choose the runtime the Postgres driver runs on`._
7. **Agent docs sync, ledger close, handover.** In `architecture.md`, add a new D entry superseding D2's Postgres and runtime clauses, plus the K-row. Update `research/rust-drivers.md`'s verdicts (`deadpool-postgres` dropped, `deadpool` adopted), `rust.md`, `shape.md` (features, commands), `crates/AGENTS.md`, the index rows, and the next handover. _Commit: `docs: record the runtime-agnostic Postgres driver and close plan-00008`._
8. **Final validation.** Run the matrix below. _Commit: none if green._

## Test matrix

| What | How | Green |
| --- | --- | --- |
| Full workspace | `just verify` | 0 new warnings, all tests |
| Postgres on tokio | `just test-pg`, three runs | conformance plus Postgres-only tests, no flake |
| Postgres on smol | the smol harness in `just test-pg` | every conformance case |
| Features | `just hack` | `runtime-tokio`, `runtime-smol`, both, and neither (builder only) build and test |
| No tokio runtime on smol | `cargo tree -e features` (above, without `tls`) | `tokio` has only `io-util` and `sync` |
| Cleanup deadline | the stalled-connection test on both runtimes | the client is discarded within the deadline |
| CLI | a live `kiseri` run against Postgres (migrate, status, `sql`) | unchanged output |
| Packaging | `cargo package` on a copy at a bumped version | every published crate packages |

## Explicitly out of scope

- Runtimes other than tokio and smol (they implement `Runtime` themselves; the docs show how).
- A statement cache (D46, issue-00002).
- TLS bundled into the crate; the user brings a connector.
- The CLI on smol.
- `kiseri-libsql`, whose `libsql` crate needs tokio; its driver plan decides that.
