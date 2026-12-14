---
status: done
created: 2026-12-14T20:21:02+07:00
plan: plan-00005-driver-conformance-suite
---

# Handover: one behavior suite runs against every driver, plan closed except its final validation

## What this session did

Ran phases 1 to 7 of plan-00005 on `feat/driver-conformance-suite` (draft PR #21). The new workspace crate `kiseri-conformance` (`publish = false`, a dev-dependency of `kiseri-sqlite` and `kiseri-postgres`) holds 86 cases, written once as `async fn`s over a `Fixture`, plus three that are generated only when a driver crate's `json`, `uuid`, or `jiff` feature is on. Each driver implements `Harness` in `tests/conformance.rs` and calls `conformance_tests!`, which makes one `#[test]` per case. Where drivers differ on purpose the difference is a field of `Profile`, not a skipped test. The hand-written driver tests the cases replace were deleted: SQLite went from 102 to 22 tests, Postgres from 63 to 32. No product code changed. Decision: D66 (the harness, the profile with each field mapped to its D or K record, the deletion rule, the rule for a gap a case exposes). The one difference found is K69, added in phase 4 and filed as issue-00005.

Ledger moves: plan-00005 phases 1 to 7 are `done` and the plan moved to `archive/` with its phase 8 still `pending`; the owner's final validation fills it in. `handover-00005` moved to `archive/` because this one is newer. `index.md` now reads K1 to K69 and D1 to D66. `issue-00005` stays open and in `issues/`.

## Commits (this slice)

- `ce1e7c9` `docs: approve the driver conformance suite plan`.
- `d6974fd` phase 1, `test: run query execution cases against every driver`: the crate, `Harness`, `Profile`, `conformance_tests!`, the seed, 9 cases.
- `a2c254c` and `c598bc7` phase 2, `test: check values, row decoding, and error kinds on every driver` and `test: add the shared value, row decoding, and error kind cases`: 16 cases (25).
- `34a8c1c` phase 3, `test: check transactions and connection pinning on every driver`: 15 cases (40).
- `24324a4` phase 4, `test: check streams and cancellation on every driver`: 14 cases (54), K69.
- `98aadbb` phase 5, `test: check schema, introspection, and migrations on every driver`: 34 cases (88).
- `5b7521f` phase 6, `docs: explain how a driver joins the conformance suite`: the "Drivers" section of `CONTRIBUTING.md`; `docsite/docs/guide/drivers.md` is unchanged.
- Phase 7: `docs: record the driver conformance suite and close plan-00005`, the commit that carries this file.

## What stayed open / the trap

- Phase 8 (final validation): the matrix of the plan over the tree as it stands (`just verify`, `just test-sqlite`, `just test-pg` three times in a row, `just hack`, `cargo package --workspace` with the version-bump trap of handover-00005). The plan sits in `archive/` with phase 8 `pending`; the validator fills the note and flips the status in place.
- `issue-00005` (`.agents/docs/issues/`): the Postgres stream yields no chunk for a statement without rows, so its count is lost. Resolved: the owner chose to fix the driver; Postgres streams a write's count as one chunk, the case asserts one behavior, `Profile::stream_reports_counts` is gone, and K69 is rewritten (the issue is in `archive/`).
- Turso and libSQL have no API yet; they are the first drivers written against the suite (implement `Harness`, fill the `Profile`).
- The trap: the Postgres cancellation cases run three rounds against a pool of two and `settle()` then takes both connections at once. A cancel that never ran fails the case; without `settle()` a last statement sleeps 30 s and the schema drop waits for it. Keep the pool at two and the wait at one second so a leaked connection fails a case soon, and never write a case that needs a third connection.
