---
status: done
created: 2026-12-12T18:12:34+07:00
plan: plan-00001-ast-and-compiler
---

# Handover: query tree and compilers landed, final validation green

## What this session did

Ran plan-00001 (roadmap Phase 0) on `feat/ast-and-compiler`: the operation-node tree, parsers, the default compiler with the SQLite and Postgres dialects, `Kiseri` with compile-only dialects, the select, insert, update, and delete builders, the expression builder and `sql` helpers, and the ported SQL expectations. Nothing runs against a database yet; `kiseri` has no driver. Phases 1 to 7 are committed and phase 8 (final validation) is done: the test matrix is green (176 nextest tests, 14 doc tests, `just lint`, `KACHE=false just verify`), with no code change. The plan is `done` and archived.

Decisions recorded in `architecture.md`: D34 (compiler hooks as a stateless trait, a private printer per compile), D35 (builder input carriers: `IntoOperand`, `IntoReference`, `IntoNames`, `IntoRows`, `IntoOrderBy`, `Expression`, `IntoRawSql`), D36 (`Kiseri` with compile-only dialects), D37 (two methods where Kysely overloads). Contracts from the plan's P3, P5, and P7 are in `rust.md`; the module map is in `shape.md`.

Ledger moves: roadmap Phase 0 is `landed (plan-00001, 3c9873b)` and Phase 1 is `next`; `index.md` has rows for the plan and this handover. The plan is in `archive/plan-00001-ast-and-compiler.md` and the index row moved with it.

## Commits (this slice)

- `594e4c2` `docs: plan the query tree and compilers for roadmap phase 0`.
- `a85ac2e` phase 1, `feat(core): add the value, error, and operation node types`.
- `7e27615` phase 2, `feat(core): parse references, aliases, operators, and values`.
- `62cdcf4` phase 3, `feat(core): compile the node tree to SQLite and Postgres SQL`.
- `2bed54e` phase 4, `feat(core): add the Kiseri entry point and compile-only dialects`.
- `5b25d00` phase 5, `feat(core): add the query builders, expression builder, and sql helpers`.
- `3c9873b` phase 6, `test(core): port Kysely's expected SQL for SQLite and Postgres` (58 ported, 155 skipped of 213 `testSql(` cases; the per-file counts are in each test file's module doc).
- `14d16e6` phase 7, `docs: record the query tree and compiler design` (adds this file).
- Phase 8 and the ledger close: `docs: close the query tree and compiler plan`.

## What stayed open / the trap

Open threads:

1. `issues/issue-00001-raw-sql-reachable-without-assert.md`, found by the phase 8 security pass: `Op::Custom(RawNode)` puts a dynamic `String` into SQL without `AssertSqlSafe` (open; needs an API decision before v0.1.0 ships), plus two node-level compiler edges that no builder reaches (`--1` from a unary minus over a negative immediate; a text immediate escapes only `'`).
2. The pull request for `feat/ast-and-compiler` (release target v0.1.0); no agent pushed it, so check `git status -sb` for the remote state first.
3. `docs/docsite-design` (not merged) edits `README.md` (wordmark, roadmap lines) and `rules.md`; `chore/docker-packaging` is also unmerged. Merge or rebase them after this branch; the README conflict should be limited to the "Example" section versus the top and roadmap lines.

Deferred work, each with where it waits:

- The join callback form (`inner_join(table, |join| …)` with `on`, `on_ref`, `on_expr`): roadmap Phase 4, name to settle with the owner.
- Many-column `set(object)` and `set_many`: chained `set` covers it; add on a use.
- A `row!` macro for insert rows: arrays of pairs read well enough (D35).
- `walk_*` helpers over the visitor: not needed by the compiler; add with the first plugin that needs one.
- The `sql!` template macro: Phase 4.
- Feature-gated `Value` variants (`Json`, `Uuid`, jiff dates): Phase 1, with the drivers that bind them.
- Aliased expressions in `select`, CTEs, set operations, `on_conflict`, `case`, functions: Phase 4.

The gap found in phase 6: `ExpressionBuilder` is created only for the `where_expr` and `having_expr` closures, and `set` has no closure form, so an expression built from the builder cannot be an assigned value ("should update one row using an expression" is skipped, `crates/kiseri/tests/update.rs:9`). The `sql` helpers cover the same SQL. Decide before Phase 1 whether `set_expr(|eb| …)` or a public `ExpressionBuilder` constructor on `Kiseri` closes it (D37).

The trap: the Kysely test cases are a mechanical port only where the call surface matches. Where kiseri differs on purpose (D16 strict references, D18 rewrites, D34 shape checks) the test asserts kiseri's output and the module doc names the difference; do not "fix" such a test to Kysely's SQL.
