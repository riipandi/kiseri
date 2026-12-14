---
status: partial
created: 2026-12-15T02:45:20+07:00
plan: plan-00008-runtime-agnostic-postgres
---

# Handover: the Postgres driver runs on any runtime, phase 8 of plan-00008 still to run

## What this session did

Ran phases 5 to 7 of plan-00008 on `feat/runtime-agnostic-postgres` (draft PR #31); the owner approved phases 5 to 8 on 2026-12-15 and picked Q6 (`wait_timeout` and `connect_timeout` stay a bounded `Duration`, an unbounded wait is rejected). Phases 1 to 4 landed earlier: the `Runtime` trait with `TokioRuntime` and `SmolRuntime`, `deadpool`'s core with kiseri's own manager, the builder in place of `from_pool`, and the cleanup deadline. The Postgres conformance suite now runs on tokio and on smol (90 cases each, 180 tests under `--all-features`); `just test-pg` and CI's Postgres job already pass `--all-features`, so neither needed a new step. The docsite, both READMEs, and the CHANGELOG describe the runtime choice, the builder, the `runtime-tokio`, `runtime-smol`, and `tls` features, and the `sslmode=prefer` caveat; every changed snippet ran in a scratch crate against the real database. D67 supersedes D2's Postgres and runtime clauses and the pool clauses of D46, K73 records the builder against Kysely's `PostgresDialectConfig`.

Ledger moves: `handover-00008` moved to `archive/` (plan-00009, its subject, is archived and done). Roadmap entries RI-3 (`connect_with`) and RI-4 (Postgres TLS) are landed by the builder and the `tls` feature. `issue-00006` was resolved earlier in the plan; `issue-00007` (connection liveness) was filed by phase 3. `index.md` is updated (the D and K counts, the plan row, the handover rows).

## Commits (this slice)

- `6d795b0` `test(postgres): run the conformance suite on smol` (phase 5; the builder's rustdoc and K73 say a timeout is always bounded).
- `a89c22b` `docs: choose the runtime the Postgres driver runs on` (phase 6: drivers guide, installation, comparison pages, READMEs, CHANGELOG).
- Phase 7: `docs: record the runtime-agnostic Postgres driver and close plan-00008`, the commit that carries this file.

## What stayed open / the trap

- **Phase 8, final validation** (`archive/plan-00008-runtime-agnostic-postgres.md`): run the test matrix (`just verify`, `just test-pg` three times, `just hack`, the `cargo tree` check for no tokio runtime on smol, the stalled-connection test on both runtimes, a live CLI run, and `cargo package` on a copy at a bumped version). Then flip the plan to `done` and move it and its index row to `archive/`. Merging PR #31 waits for the owner.
- **Open issues**: `issues/issue-00002-execution-audit-leftovers.md` (one `considering` item: the hot-path copies, measured by `just bench`) and `issues/issue-00007-postgres-connection-liveness.md` (`considering`: `SmolRuntime` sets no TCP keepalive, `tcp_user_timeout` and `keepalives_idle` are applied on neither runtime, and `recycle` only checks `is_closed`).
- **Not tested: a live TLS handshake.** The test container has no TLS server, so the tests prove the builder accepts a connector and asks it for the `host` name, and that `sslmode=require` fails and `prefer` goes on in the clear against a server without TLS. A handshake against a TLS server stays unproven.
- **Trap: a test that opens a raw `tokio-postgres` client on the smol thread has no tokio reactor.** `tests/common/mod.rs` runs the raw client's connection on the current tokio runtime or, when none runs, on a background current-thread runtime of the test binary; a new helper must go through `raw_client`. The conformance macro generates a module named `conformance`, so two harnesses in one file go in two modules of their own.
- **Trap: a test gated on one runtime feature breaks `just hack`.** `cargo hack --each-feature` builds `driver`, `runtime-smol`, and `runtime-tokio` on their own, so a test file or module that names `TokioRuntime` needs `cfg(feature = "runtime-tokio")`, and the cleanup test of `driver.rs` needs one runtime feature.

Suggested skills for the next session: `agent-docs` (closing the ledger after phase 8), `ship` only when the owner asks to merge.
