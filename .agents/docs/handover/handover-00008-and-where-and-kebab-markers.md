---
status: partial
created: 2026-12-15T01:15:11+07:00
plan: plan-00009-and-where-and-kebab-markers
---

# Handover: and_where and kebab-case markers landed, final validation of plan-00009 still to run

## What this session did

Ran phases 1 to 4 of plan-00009 on `refactor/and-where-and-kebab-markers` (draft PR #30); the owner approved every phase on 2026-12-15. The filter methods `where_`, `where_ref`, and `where_expr` are `and_where`, `and_where_ref`, and `and_where_expr` on the select, update, and delete builders and on `CreateIndexBuilder` (no `or_where`, no alias; K72, D37). The SQL migration markers are `-- +kiseri-up`, `-down`, `-no-transaction`, `-statement-begin`, and `-statement-end`; goose's spelling is a `MigrationError::Parse` that names the replacement, and any other `-- +kiseri…` line lists the five (D8, K26, K66). Emitted SQL and the migrator's behavior did not change; the compiler's private `where_` visitor keeps its name.

Ledger moves: `handover-00007` moved to `archive/` (its open threads, plan-00007's phase 9 and the order of plan-00009 before plan-00008, are settled: plan-00007 archived and plan-00009 ran first). `index.md` is updated: the plan-00009 row, the K and D counts (K1 to K72), and the handover rows. plan-00009 stays in `plans/` with phase 5 `pending`; it archives after the matrix runs.

## Commits (this slice)

- `ca8d0bf` `refactor(core): rename where_ to and_where` (phase 1, K72, D37).
- `4940e53` `refactor(core): write migration markers in kebab-case` (phase 2, D8, K26, K66).
- `f5dbbab` `docs: use and_where and the kebab-case migration markers` (phase 3: 12 docsite pages, the home page snippet, two example READMEs, the CHANGELOG).
- Phase 4: `docs: record the and_where and marker renames and close plan-00009`, the commit that carries this file.

## What stayed open / the trap

- **Phase 5, final validation** (`archive/plan-00009-and-where-and-kebab-markers.md`): the tester runs the matrix: `just verify`, `just test-sqlite`, `just test-pg` (three runs), `just hack`, `cargo nextest run -p kiseri` (every snapshot with unedited SQL), the 13 SQLite examples against `main`'s output, and the stale-name grep. Then flip the phase and the plan to `done` and move the plan and its index row to `archive/`. Merging PR #30 waits for the owner.
- **plan-00008** (`plans/plan-00008-runtime-agnostic-postgres.md`, awaiting approval): a `Runtime` trait, `deadpool`'s core in place of `deadpool-postgres`, a builder in place of `from_pool`, and the cleanup deadline. It names none of the renamed methods or markers, so it needs no rewrite for plan-00009. Its approval also unblocks the first open item of issue-00002.
- **Open issues**: only `issues/issue-00002-execution-audit-leftovers.md` (two `considering` items: the Postgres cleanup deadline, plan-00008 phase 4; the hot-path copies, measured by `just bench`).
- **Trap: the stale-name grep matches the new names.** `where_ref\(` and `where_expr\(` also match `and_where_ref(` and `and_where_expr(`; use `\bwhere_` (the underscore of `and_where` is a word character, so `\b` skips it). The compiler's private `where_` visitor, the parser's old-name table and its tests, the K72, D8, and D37 entries, the plan, and the CHANGELOG entries that name the renames are the only expected hits.
- **Trap: `grep` in this shell skips hidden directories** and zsh refuses an unquoted `--include=*.md`. Use `/usr/bin/grep -rn` and quote the glob.
- **Trap: a marker is lowercase.** `-- +kiseri-Up` is an unknown marker, not an old one, because the kebab names are matched exactly; only goose's spelling (`-- +kiseri Up`, any case) gets the "use ... instead" message.

Suggested skills for the next session: `agent-docs` (closing the ledger after phase 5), `ship` only when the owner asks to merge.
