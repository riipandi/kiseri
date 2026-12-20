---
status: done
created: 2026-12-18T17:04:45+07:00
plan: plan-00017-turso-and-libsql-drivers
---

# Handover: Turso and libSQL drivers are built and documented; superseded by handover-00016 (v0.2.0 released, plan-00017 archived)

## What this session did

Executed plan-00017 phases 3 to 11 on `feat/turso-and-libsql-drivers` (draft PR #64; phases 1 and 2 were done earlier on the same branch). `kiseri-turso` and `kiseri-libsql` run the shared conformance suite (113 cases with the value features, per driver; Turso on memory and on a file), the `kiseri` command reaches both, the MSRV is 1.90, and the docsite, READMEs, release notes, and agent docs say so. **Phase 12 (final validation) and the merge are open.** The plan stays in `plans/` with status `in-progress`: the owner closes it in Phase 12, which archives it. `handover-00014` moved to `archive/` because this one is newer.

## Commits

- `74df8eb` (Phase 1) research notes and D75; `e86a654` (Phase 2) the conformance `Profile` fields `temp_tables`, `ignore_query_finishes`, `migration_lock`.
- `5020331` (Phase 3) `TursoDriver` (K113, K114); `56401fd` (Phase 4) encryption and MVCC (K115); `969f649` (Phase 5) sync (K116); follow-ups `d6b7d3b` (wipe Kiseri's copy of the key) and `b525c37` (`pull_timeout`).
- `2bc3dd5` (Phase 6) `LibsqlDriver` (K117, K118); `cec0815` (Phase 7) the migration lock row (K119, D24 amended).
- `d8776ef` (Phase 8) the CLI features, URL forms, and token rules (K120).
- `8cce945` (Phase 9) packaging and the CI jobs `turso`, `turso-sync`, `libsql`.
- `867a8e5` `*.localhost` counts as local, `9c8de82` MSRV 1.90 (both owner picks, 2026-12-18).
- `14b0463` (Phase 10) the docsite in both languages, the READMEs, and the release notes; this slice's ledger commit is Phase 11.

CI was green on every commit that touched code or CI (12 jobs: lint, build, each-feature, MSRV 1.90, Postgres 17 to 19, Turso, Turso sync, libSQL).

## Owner picks that changed the plan

- **TLS in the CLI (T15, D75, issue-00009).** The owner approved `hyper-rustls` 0.24 for `kiseri-cli`, then its graph reported seven advisories (rustls 0.21.12, rustls-webpki 0.101.7, webpki-roots 0.25.4); the agent stopped, and the owner chose to add no dependency and no ignore until `libsql` moves to `hyper` 1. The CLI refuses `libsql://` and `https://` with a message that says so; the TLS handshake was never run.
- **`with_database`** replaced the `configure` closure the plan named, which `libsql` 0.10.0 cannot support: the caller builds the `libsql::Database` with a connector and a namespace.
- **`*.localhost`** is local for the guard and the cleartext warning (the local `sqld` picks its namespace from the first Host label, so a local URL is `http://<namespace>.localhost:8080`).
- **MSRV 1.90** for the whole workspace (R7 superseded, T10 amended); the release notes call it breaking.

## Validation

| Check | Result |
| --- | --- |
| `just verify` | exit 0 on the Phase 10 tree (docs only) and on the earlier code commits; the `kiseri-cli` runner test flaked once, see issue-00008 |
| `just test-turso`, `just test-turso-sync`, `just test-libsql` | green: 113 conformance cases per target, the sync tests against a local `tursodb` `v0.9.0-pre.9`, 13 libSQL specifics |
| `just test-sqlite`, `just hack` | green at Phases 8 and 9 |
| `cargo +1.90.0 check --workspace --all-features --all-targets --locked` | ok |
| `cargo publish --workspace --dry-run --locked` | 7 crates packaged |
| Live CLI runs | a Turso file under `/tmp` and a local `sqld` namespace: init, `migration:run/status/rollback/fresh`, `sql`, `schema:generate`, `database:*`; two concurrent `migration:run` against `sqld` migrated once |
| Docs | `just docsite-build`, `rumdl check .`, `check-locales` ok; every Rust snippet of the two driver pages ran (Turso memory, file, encryption, MVCC, libSQL `connect`, `builder`, `with_database`; the `sync` snippet compiled) |

## What stayed open / the traps

- **Phase 12**: the test matrix, `rust-verify-harden`, `security-review` over `origin/main..HEAD`, `cargo audit`, a `workflow_dispatch` release dry run with the CLI features on, and the review of the `chrono` ignore (RUSTSEC-2026-0543) in `deny.toml`. The release (v0.2.0) is a separate `ship` run; the merge waits for the owner.
- **Never exercised:** Turso Cloud (sync and TLS handshakes), a hosted libSQL over `https://`, and a `LockTimeout` after an hour. A test against Turso Cloud needs the owner's account and `turso auth login` (`rules.md`, "Turso tools").
- **Trap: the libSQL lock is a 60 second lease, renewed at the start of every migration.** A migration that runs longer than the lease while another run waits can be taken over and rolled back; there is no heartbeat, because sqld gives its write slot to any connection that writes once a transaction is 5 seconds old (a read does not), so a waiter must poll with reads. The escape hatch for a dead run is `update kiseri_migration_lock set locked_at = 0`.
- **Trap: `turso` is pinned to a pre-release** (`=0.9.0-pre.10`) and `tursodb` for the sync tests to `v0.9.0-pre.9`; bump both together and rerun `just test-turso` and `just test-turso-sync`.
- **Trap: a local `sqld` needs a namespace** from the first Host label; `http://127.0.0.1:8080` fails with "Namespace `127` doesn't exist". Create one through the admin port (`POST /v1/namespaces/<name>/create`) and delete it when done.
- **Trap: the docs recommend `hyper-rustls` 0.24** for `with_database`, whose graph carries advisories; the pages tell the reader to audit their own tree.
- **issue-00008 (flaky runner test)** fired a second time during Phase 8; the harness fix is still pending.
