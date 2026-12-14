---
status: partial
created: 2026-12-14T19:17:59+07:00
plan: plan-00006-dialects-in-driver-crates
---

# Handover: the dialects moved into their driver crates, final validation pending

## What this session did

Ran phases 1 to 7 of plan-00006 on `refactor/dialects-in-driver-crates` (draft PR #20). `kiseri` now names no database: `kiseri::dialect` holds the `Dialect` and `DialectAdapter` traits, and `kiseri-sqlite` and `kiseri-postgres` each hold their compiler, adapter, introspector, and dialect under `src/dialect/`, exported at the crate root beside the driver. The driver is the default feature `driver` of each crate, so `default-features = false` gives the dialect alone (`cargo tree` shows no `rusqlite`, no `tokio-postgres`, no `deadpool`). The core made `driver::NoDriver`, `migration::DEFAULT_MIGRATION_TABLE`, and `introspection::query(db, AssertSqlSafe<&'static str>, Vec<Value>)` public for that, so the catalog and lock statements became literals. Decision: D65 (the move, the feature, the three public items, the test layout); difference from Kysely: K68; D7 is superseded. Owner picks: feature name `driver`, default on; the `AssertSqlSafe` statement runner (2026-12-14).

`kiseri` takes `kiseri-sqlite` and `kiseri-postgres` as path-only dev-dependencies (`default-features = false`), so `cargo publish` drops them. The core unit tests that compiled a dialect moved to `crates/kiseri/tests/` (`query_builder.rs`, `query_compiler.rs`, `ddl_compiler.rs`, `kiseri_instance.rs`, `migrator_compile_only.rs`); counts: core unit 177 to 82, core integration 227 to 321, doc tests 13 to 13, workspace 702 nextest and 49 doc tests before and after.

Ledger moves: plan-00006 phases 1 to 7 are `done` in its frontmatter and the plan stays in `plans/` until phase 8 closes; `handover-00004` moved to `archive/` because this one is newer (the live directory keeps the newest and any `partial` one). The number skips 00005 on purpose, as the plan names handover-00005.

## Commits (this slice)

- `71abbba` phase 1, `refactor(core): expose what a dialect outside the core needs`.
- `9b108ce` phase 2, `refactor(sqlite): move the SQLite dialect into kiseri-sqlite`.
- `f837ed2` phase 3, `refactor(postgres): move the Postgres dialect into kiseri-postgres`.
- Phase 4 has no commit of its own: phases 2 and 3 carried the test moves, and its note in the plan records the counts.
- `9f18ff4` phase 5, `refactor: import the dialects from their driver crates`.
- `8caf879` phase 6, `docs: import the dialects from their driver crates`.
- Phase 7: `docs: record the dialects in their driver crates and close plan-00006`, the commit that carries this file.

## What stayed open / the trap

- Phase 8 (final validation, run by the owner): the matrix in the plan, plus the plan's archive and the merge. Next action: `just verify`, `just hack`, `just test-sqlite`, `just test-pg`, the publish check below, the 11 examples, `just docsite-build`, and the CLI live run of plan-00004 on SQLite under `/tmp`.
- The trap: `cargo publish --workspace --dry-run` fails on this tree as it stands, and not because of the change. `0.0.0` of every crate exists on crates.io, so Cargo verifies `kiseri-sqlite` and `kiseri-postgres` against the published `kiseri-0.0.0` (no `NoDriver`, no `DEFAULT_MIGRATION_TABLE`) instead of the local package. Check publishing on a copy of the tree with the workspace version bumped (for example 0.9.0 in `[workspace.package]` and `[workspace.dependencies]`), and give each run a fresh `CARGO_TARGET_DIR`: a reused target directory keeps the first run's packaged tarballs and fails with stale code. With that, all seven crates verify and the dev-dependency cycle does not appear.
- A unit test inside `kiseri` cannot use a dialect crate (the dev-dependency cycle links a second copy of `kiseri` into unit tests); a test of dialect SQL belongs in `crates/kiseri/tests/`.
- Scratch directories the agent could not remove (`rm -rf` was denied): `/tmp/kiseri-pub`, `/tmp/kiseri-pub-target`, `-target2`, `-target3`, `/tmp/kiseri-main-target`, `-target2`, `/tmp/kiseri-before`, `/tmp/kiseri-docsnips`.
