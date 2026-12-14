---
status: resolved
created: 2026-12-13T22:10:00+07:00
updated: 2026-12-15T00:06:50+07:00
summary: "Two edges of the migrator's table name: status() read another schema's table (resolved), and the introspector hides only the default table name, not the one set with Migrator::table (resolved, plan-00007 phase 5)."
count: 2
---

# Migrator table name edges

Found while removing the Postgres test mutex (issue-00003 fix) and while writing the docsite pages of plan-00003. Both are about how the migrator's table is found by name; neither loses data. Item 1 was fixed after the plan closed.

## `status()` reads the wrong schema when another schema holds the table

- status: resolved (follow-up to plan-00003, `8073b18`)
  area: kiseri/migration (`Migrator::read_status_rows`, `crates/kiseri/src/migration/migrator.rs:345`)
  summary: with no schema in the table name, the existence check accepts a table of that name in any schema (`wanted.schema.as_ref().is_none_or(..)`, `:350-356`), then reads it unqualified, so it reads the first schema of `search_path`. When the table exists in another schema but not in the current one, `status()` fails with `42P01 relation "kiseri_migration" does not exist` instead of showing every migration as pending. Reproduced on Postgres by running `status_reads_without_creating_the_table` (`crates/kiseri-postgres/tests/migration.rs`) concurrently with the other migration tests, which keep their own `kiseri_migration` in their own schemas; it failed in 4 of 5 runs without the test mutex. The mutating operations are not affected, since they create the table unqualified in the current schema.
  plan: `read_status_rows` now looks for an unqualified name in the schema `ensure_table` creates it in, the connection's `current_schema()` on Postgres (`current_schema`, `crates/kiseri/src/migration/migrator.rs`; SQLite has no schemas and matches as before), and in the named schema for `schema.table`. The coordinator suggested `to_regclass` or the first schema of `search_path` that holds the table; that would let `status` read a table in a later schema while `migrate_*` creates and reads a new one in the first, so it would disagree with them. Kysely's `#doesTableExist` has the same any-schema match (K54). Evidence: `status_ignores_a_same_named_table_in_another_schema` (`crates/kiseri-postgres/tests/migration.rs`) fails with `42P01` on the old code.
  trigger: none.

## The introspector hides only the default migration table name

- status: resolved (plan-00007 phase 5; K71)
  area: kiseri/introspection (`DEFAULT_MIGRATION_TABLE`, `crates/kiseri/src/migration/mod.rs:21`)
  summary: `get_tables` leaves out `kiseri_migration`, a constant, unless `with_internal_tables` is set (`crates/kiseri-sqlite/src/dialect/sqlite_introspector.rs:70`, `postgres_introspector.rs:98`). A migrator configured with `Migrator::table("schema_history")` keeps a table the introspector lists as an ordinary user table, so Phase 5's codegen would emit a model for it. `Migrator::status` itself reads with `with_internal_tables: true`, so it is unaffected.
  plan: plan-00007 phase 5 fired the trigger early: `DatabaseMetadataOptions` gained `migration_table: Option<String>` (`crates/kiseri/src/introspection/mod.rs:46`), `None` hides `kiseri_migration`, `Some(name)` hides that name instead, as `table` or `schema.table`. Both introspectors apply it with the name bound (`crates/kiseri-sqlite/src/dialect/sqlite_introspector.rs:62`, `crates/kiseri-postgres/src/dialect/postgres_introspector.rs:53`). On SQLite `main.name` hides `name` and another schema hides nothing, since only `main` is read. The CLI passes its configured name to its one introspection call (`crates/kiseri-cli/src/database.rs:177`); no CLI command lists tables with the default hiding.
  evidence: `a_renamed_migration_table_is_left_out_instead` (`crates/kiseri-conformance/src/cases/introspect.rs`, runs on SQLite and Postgres): a renamed table is hidden, listed with `with_internal_tables`, a table called `kiseri_migration` shows when another name is configured, the qualified form hides only in its schema, and `a.b.c` fails with `InvalidReference`. A live `kiseri` run on a scratch SQLite database with `[migrations] table = "schema_history"` migrated into `schema_history` and `migration:fresh` listed and dropped it (its listing uses `with_internal_tables`). `just verify`, `just test-sqlite`, `just test-pg`, `just hack` green.
  trigger: none. Kysely hides only its default names (`sqlite-introspector.ts:68-71` at the pinned commit), so the field is a difference (K71).
