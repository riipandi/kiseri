---
status: done
created: 2026-12-16T14:06:41+07:00
plan: plan-00012-surface-parity
---

# Handover: Kysely's everyday surface, plugins, merge, and transaction settings landed on one branch

## What this session did

Ran the last three phases of plan-00012 on `feat/surface-parity` (PR #41); phases 1 to 9 were done in earlier sessions. Phase 10 checked every docsite page against the tree and fixed the leftovers (roadmap step 5, the homepage status list, the SeaQuery comparison text, `MergeInto` in the dialect page, three error rows, the release notes count, the Postgres versions of the merge features). Phase 11 added D69 (rules S1 to S6 and picks Q1 to Q9), marked the owner-accepted gaps in K93, K95, K98 to K100, and K103, corrected the test counts in `shape.md`, and named the function-name and JSON-member gates in `rust.md`. Phase 12 ran the gates and a security review of `main..HEAD`, then closed the ledger: the plan moved to `archive/`, `handover-00010` moved to `archive/`, and the roadmap and index rows changed.

Ledger moves: roadmap Phase 4, RI-1, and RI-5 are landed. The agent docs now say K1 to K103 and D1 to D69.

## Commits

- `cc407b5` phases 1 to 7 (aliased expressions, joins, functions and case, set operations and CTEs, on conflict, JSON, plugins), `6c55655` phase 8 (merge), `ddf964c` phase 9 (transaction settings).
- `2a04d31` `docs: the full query surface in the guide` (phase 10), `0aa31ae` `docs: record surface parity and close plan-00012` (phase 11), and phase 12 (`docs: close plan-00012 and write its handover` and `docs: record the final validation and handover of plan-00012`), the commits that carry this file.

## What stayed open / the trap

- **Merging PR #41 waits for the owner.** The first release is v0.1.0; do not tag until the owner says the core features are done.
- **The guide is one page.** The plan asked for `query-builder.md` to split into subpages; it did not, so no URL moved. At about 900 lines a split is worth a later docs change (every link to a section anchor needs fixing, and Rspress has no redirects).
- **Merge needs Postgres 17 for three features.** `when_not_matched_by_source`, `returning`, and `merge_action()` need 17, and `merge` and `then_do_nothing` need 15; the tests run on 18 only, so the lower bounds come from the Postgres release notes, not a run.
- **Trap: `just test-pg` needs `DATABASE_URL`, and `just` loads only a `.env`.** Export it from `.env.example` (`set -a; . ./.env.example; set +a`) without printing it.
- **Trap: the conformance count is 100 without the value features and 103 with them**; `cases.rs` holds 34 plus the 3 gated ones.
