---
status: partial
created: 2026-12-15T00:06:43+07:00
plan: plan-00007-open-issue-items
---

# Handover: open issue items settled, final validation of plan-00007 still to run

## What this session did

Ran phases 1 to 3 and 5 to 8 of plan-00007 on `fix/open-issue-items` (draft PR #29); the owner approved every phase on 2026-12-14. Phase 4, the Postgres cleanup deadline, was cancelled the same day and moved to plan-00008, which sets it through the runtime trait's `sleep` instead of tokio's `time` feature, so nothing about a deadline ships in this plan. The plan fixed a compiler edge (a unary minus before a negative operand, K70), made decode errors leave the number out, made the SQLite cancel threads end when the worker dies, added `DatabaseMetadataOptions::migration_table` (K71), and measured the hot-path copies and the Postgres prepare round trip instead of changing them (`just bench`; the numbers are in issue-00002).

Ledger moves: issue-00001 (all three items resolved) and issue-00004 (both resolved) moved to `archive/`; issue-00002 stays in `issues/` with its rollup now `considering`, because two items are not terminal (below). `handover-00006` moved to `archive/` because this one is newer. plan-00007 stays in `plans/` with phase 9 `pending`; it archives after the matrix runs. `index.md` is updated for all of these.

## Commits (this slice)

- `4ed034d` `fix(core): space a unary minus before a negative operand` (phase 1, K70).
- `42e6eb8` `fix(core): leave the integer out of decode errors` (phase 2).
- `0240e63` `fix(sqlite): stop cancel threads when the worker is gone` (phase 3).
- `4131c02` `feat(core): hide a renamed migration table from the introspector` (phase 5, K71).
- `ffda250` `test: time the driver hot paths` (phase 6, `just bench`).
- `0162d19` `fix(core): word the bool decode error like the others` (follow-up of phase 2: `expected bool, found integer`).
- `546ab16` `docs: describe the renamed migration table option` (phase 7: `schema.md`, `migrations.md`, three `CHANGELOG` lines under `### Fixed` and one under `### Added`).
- Phase 8: `docs: close plan-00007`, the commit that carries this file.

## What stayed open / the trap

- **Phase 9, final validation** (`plans/plan-00007-open-issue-items.md`): the tester runs the matrix: `just verify`, `just test-sqlite`, `just test-pg` three times, `just hack`, `cargo nextest run -p kiseri`, a live `kiseri` run on a scratch SQLite database under `/tmp` with `table = "schema_history"`, and `just bench`. Then flip the phase and the plan to `done` and move the plan and its index row to `archive/`. Merging PR #29 waits for the owner.
- **plan-00009** (`plans/plan-00009-and-where-and-kebab-markers.md`, awaiting approval): `where_` becomes `and_where` (and the `_ref`, `_expr` forms) and the SQL migration markers become kebab-case (`-- +kiseri-up`). Recommended first: it only renames public names and markers, emitted SQL is unchanged, and it is the smaller change, so plan-00008 is written against the final names and the docs and examples are touched once.
- **plan-00008** (`plans/plan-00008-runtime-agnostic-postgres.md`, awaiting approval): a `Runtime` trait, `deadpool`'s core in place of `deadpool-postgres`, a builder in place of `from_pool`, and the cleanup deadline (its phase 4). Its approval also unblocks the first open item of issue-00002.
- **Open issues**: only `issues/issue-00002-execution-audit-leftovers.md`. Its Postgres cleanup deadline item is `considering`, trigger plan-00008 phase 4. Its hot-path item is `considering` with a trigger from the measurements: values of 1 MiB or more bound at a high rate (SQLite copy is half its overhead) or many short statements on Postgres (the prepare is about half the per-query time, the bounded statement cache of D46); re-run `just bench` on the target machine first. No other issue is open.
- **Trap: `grep` in this shell skips hidden directories** (it behaves like ripgrep), so `grep -r issue-00001 .agents` finds nothing. Use `/usr/bin/grep -rn` when checking for dangling references after an archive move.
- **Trap: a new public field breaks struct literals.** `DatabaseMetadataOptions { with_internal_tables: true }` stopped compiling when `migration_table` was added; the docsite and CHANGELOG now say `..Default::default()`. A rename or new field of a public struct needs a grep of `docsite/docs/` for the literal, not only of the crates.

Suggested skills for the next session: `agent-docs` (closing the ledger after phase 9), `ship` only when the owner asks to merge.
