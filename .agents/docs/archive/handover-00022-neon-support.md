---
status: done
created: 2026-12-23T13:50:34+07:00
plan: plan-00021-neon-support
---

# Handover: Neon and transaction poolers, ready for v0.8.0

## Outcome

Plan-00021 phases 1 to 7 are done on `feat/neon-support` (draft PR #97). Phase 8, the final validation and the release, waits for the owner's word. The workspace still says 0.7.0: the version bump, `## Unreleased` of `docsite/docs/0.x/en/releases.md` becoming `## v0.8.0`, the "v0.7.0 is the latest" lines of the docsite, the tag, and the publish belong to the release step (`ship`).

## What landed

- **Phase 1** (`10b93d9`): the `pgbouncer` service in `compose.yaml`, `just test-pgbouncer`, and the `PgBouncer integration` CI job.
- **Phase 2** (`c97e925`): `PostgresDriverBuilder::transaction_pooler`, cancellation by protocol request behind a pooler, and the `neon` feature. K195.
- **Phase 3** (`db5060d`): `Driver::keeps_session` and `MigrationError::NoSession`. K196.
- **Phase 4** (`066f812`): recovery of a statement a schema change outdated. K197.
- **Phase 5** (`2ca8048`, `a641c8c`, `b8e52af`): the CLI refuses a pooled URL before it drops anything, `just test-neon`, and `transaction_pooler` in `kiseri.toml`.
- **Phase 6** (`f6aa8b5`): the Neon guide and the pooler section in both languages, the pages that list databases, `PRODUCT.md`, the README of `kiseri-postgres`, and the release notes.
- **Phase 7** (this commit): D79, `shape.md`, `rust.md`, `rules.md`, `crates/AGENTS.md`, DR-1 landed, and this handover.
- **CI, on the way** (`7d584c1`, `049a9f4`): phase 1 made `ci-rust.yml` invalid YAML, so no Rust job ran until `7d584c1`; then kache's daemon refused to start, because the setup action's own config file lacked the S3 remote the environment names.

## Traps

- **`query_typed` hangs in `tokio-postgres` 0.7.19** on a large result with a column type the connection has not met (upstream issue #1420). It would fix the replaced-column case, so do not reach for it before a release fixes the hang.
- **`transaction_pooler = false` in `kiseri.toml` means "the host decides".** The builder's `transaction_pooler(false)` does switch the setting off for a pooled Neon host.
- **`migration:run` through an unnamed pooler still succeeds.** The driver cannot detect a pooler other than Neon's; the user has to name it.
- **Neon URLs are secrets.** `just test-neon` reads two keys of `.env.neon` and prints neither.

## Validation

| Check | Result |
| --- | --- |
| `just test-neon` | passed on both endpoints of the owner's database (Postgres 18.7) at `2ca8048`; not run again after the config key |
| `just test-pg`, `just test-pgbouncer` | passed at `2ca8048`; `test-pgbouncer` again at `b8e52af` |
| `just test`, lint, doc, deny | passed at `2ca8048`; clippy and the CLI's unit, migration, and Neon tests again at `b8e52af` |
| Docsite | `check-locales.mjs` and `just docsite-build` pass; every Rust snippet of the new pages ran |
| Security review | phases 2 to 4, no vulnerability; one data defect, in issue-00014 |

Not tested: `sslmode=disable` against a real Neon host (it follows from the code and the unit tests), and a forged certificate chain.

## What stays open

- **Phase 8,** with the matrix of the plan, then plan-00021 to `archive/`.
- **issue-00014,** one item: behind a pooler, a column replaced by one of the same type can be read under its old name. The docs say to name the columns.
- **A suspended compute** took 4.3 s to answer in one measurement, against a connect limit of 5 s. The docs show a longer limit for the driver; the CLI has no setting for it.
- **ClickHouse** is next, in v0.9.0 (roadmap-00002, DR-3).
