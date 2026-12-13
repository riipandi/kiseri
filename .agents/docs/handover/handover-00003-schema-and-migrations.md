---
status: partial
created: 2026-12-13T23:18:28+07:00
plan: plan-00003-schema-and-migrations
---

# Handover: schema builders, introspectors, and the Migrator built; final validation open

## What this session did

Ran plan-00003 (roadmap Phase 2) on `feat/schema-and-migrations` (draft PR #12). `db.schema()` now runs `create_table`, `alter_table`, `drop_table`, `create_index`, and `drop_index` on SQLite and Postgres, `db.introspection()` lists tables and columns, and `Migrator::new(&db, migrations).migrate_to_latest()` applies SQL and Rust migrations in batches, each in its own transaction with its row, with SHA-256 checksums and a Postgres advisory lock. `kiseri::migrations!` embeds a folder at compile time, so the `derive` feature became `macros`. Phases 1 to 8 are done; phase 9 (final validation) is not started.

Decisions are in `architecture.md`: D50 (schema builders), D51 (DDL nodes, strict data types), D52 (defaults, `E'...'` on Postgres), D53 (introspectors), D54 (migration locks, the polled Postgres lock), D55 (a migration is a value, SQL files), D56 (Rust migrations and `migrations!`, the `macros` feature), D57 (the Migrator), D58 (results through `Result`, `Irreversible`). The Kysely differences are K34 to K53. The owner picks Q1 to Q4 are in D50, D56, D58, and D53.

Ledger moves: `issue-00001` item 3 is `resolved` (`3567f16`); `issue-00003` (the lock deadlock) is `resolved` (`2d12635`) and archived; `issue-00004` is new (two open items, with triggers); roadmap Phase 2 is `landed (plan-00003, 2d12635)` and Phase 3 is `next`; `handover-00002` moved to `archive/`; `index.md` has the rows. The plan stays `in-progress` until phase 9.

Docs: `guide/schema.md` and `guide/migrations.md` are new; the root README example creates its tables with the schema builders and still runs as a doc test of `kiseri-sqlite`; the changelog notes that `Dialect::create_introspector` is required and that `derive` is now `macros`. Every docsite snippet ran in a scratch crate under `/tmp` on in-memory SQLite and on Postgres (in a schema the scratch program created and dropped).

## Commits (this slice)

- `3567f16` phase 1, `feat(core): compile create, alter, and drop statements`.
- `5ebbda6` phase 2, `feat(core): add the schema builders`.
- `11cd804` phase 3, `feat(core): introspect SQLite and Postgres schemas`.
- `3f64ba6` phase 4, `feat(core): read SQL migration files`.
- `a8e70dd` phase 5, `feat(core): run migrations with batches, checksums, and locking`.
- `a6664bc` phase 6, `feat(macros): embed migrations with migrations!`.
- `2d12635` the lock fix, `fix(core): wait for the Postgres migration lock without blocking`.
- `fdf143f` phase 7, `docs: document schema builders and migrations`.
- Phase 8: `4ce424b` `docs: close the schema and migrations plan` (only the archive move of `handover-00002`, because of a staging slip) and `558075f` `docs: record the schema and migrations decisions and close the ledger` (the body, and this file).
- Ledger commits along the way: `b8c82e5`, `1cbc5a5`, `d2a5662`, `1ebc312`, `a63fa4d`.

## What stayed open / the trap

Open threads:

1. Phase 9, final validation: the test matrix over the tree as it stands, `rust-verify-harden`, and `security-review` (the strict data types, the `E'...'` defaults, and the one `AssertSqlSafe` site for migration text touch quoting and raw SQL). Findings below medium go to an issue file. After it, archive `plans/plan-00003-schema-and-migrations.md` and move its `index.md` row.
2. `issues/issue-00004-migrator-table-name-edges.md`: `Migrator::status` reads the wrong schema when another schema holds a `kiseri_migration` (a `42P01` in the Postgres tests when they ran together), and the introspector hides only the default table name. Both are open with triggers; neither loses data.
3. The pull request for `feat/schema-and-migrations`; merging and cutting v0.1.0 wait for the owner. Release only after the core features are done.
4. The timeout of the Postgres lock is an `Error::Driver` (an `io::ErrorKind::TimedOut`), to avoid a new public name; a `MigrationError::LockTimeout` variant is the alternative if the owner wants one. It has no test: waiting an hour is not testable without a configurable timeout.

The traps:

- The Postgres migration tests take turns through a static mutex, and removing it fails: all five trial runs did, for reasons that are not the deadlock (database-wide `pg_locks`, a timed lock, a test that expects to take the lock first, and the `status()` schema edge). Do not drop it without fixing `issue-00004` item 1 and rewriting those assertions.
- A blocking `pg_advisory_lock` brings the deadlock back (D54). Any lock wait must be short statements that hold no snapshot while they wait on another session.
- `just test-pg` needs `DATABASE_URL` exported when there is no `.env` (`.env.example` holds the throwaway test value); `just` loads `.env` only if it exists, and the recipe stops with a message otherwise.
- A new file in a `migrations!` folder is not noticed without `println!("cargo:rerun-if-changed=migrations");` in `build.rs`, since `proc_macro::tracked::path` is still unstable on Rust 1.100. An edit to an existing file is noticed through `include_str!`. The docsite and the macro's rustdoc say so.
- Citations drift. Re-check a cited `file:line` after any edit to `migrator.rs`, `postgres_adapter.rs`, or `error.rs`; the records in D50 to D58 cite them.
