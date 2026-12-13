---
status: open
created: 2026-12-13T22:10:00+07:00
updated: 2026-12-13T23:22:08+07:00
summary: "Two edges of the migrator's table name: status() read another schema's table (resolved), and the introspector hides only the default table name, not the one set with Migrator::table (open; Kysely does the same)."
count: 2
---

# Migrator table name edges

Found while removing the Postgres test mutex (issue-00003 fix) and while writing the docsite pages of plan-00003. Both are about how the migrator's table is found by name; neither loses data. Item 1 was fixed after the plan closed.

## `status()` reads the wrong schema when another schema holds the table

- status: resolved (follow-up to plan-00003, the commit `fix(core): read migration status from the table migrations use`; hash below)
  area: kiseri/migration (`Migrator::read_status_rows`, `crates/kiseri/src/migration/migrator.rs:346`)
  summary: with no schema in the table name, the existence check accepts a table of that name in any schema (`wanted.schema.as_ref().is_none_or(..)`, `:350-356`), then reads it unqualified, so it reads the first schema of `search_path`. When the table exists in another schema but not in the current one, `status()` fails with `42P01 relation "kiseri_migration" does not exist` instead of showing every migration as pending. Reproduced on Postgres by running `status_reads_without_creating_the_table` (`crates/kiseri-postgres/tests/migration.rs`) concurrently with the other migration tests, which keep their own `kiseri_migration` in their own schemas; it failed in 4 of 5 runs without the test mutex. The mutating operations are not affected, since they create the table unqualified in the current schema.
  plan: `read_status_rows` now looks for an unqualified name in the schema `ensure_table` creates it in, the connection's `current_schema()` on Postgres (`current_schema`, `crates/kiseri/src/migration/migrator.rs`; SQLite has no schemas and matches as before), and in the named schema for `schema.table`. The coordinator suggested `to_regclass` or the first schema of `search_path` that holds the table; that would let `status` read a table in a later schema while `migrate_*` creates and reads a new one in the first, so it would disagree with them. Kysely's `#doesTableExist` has the same any-schema match (K54). Evidence: `status_ignores_a_same_named_table_in_another_schema` (`crates/kiseri-postgres/tests/migration.rs`) fails with `42P01` on the old code.
  trigger: none.

## The introspector hides only the default migration table name

- status: open
  area: kiseri/introspection (`MIGRATION_TABLE`, `crates/kiseri/src/introspection/mod.rs:18`)
  summary: `get_tables` leaves out `kiseri_migration`, a constant, unless `with_internal_tables` is set (`sqlite_introspector.rs:52`, `postgres_introspector.rs:94`). A migrator configured with `Migrator::table("schema_history")` keeps a table the introspector lists as an ordinary user table, so Phase 5's codegen would emit a model for it. `Migrator::status` itself reads with `with_internal_tables: true`, so it is unaffected.
  plan: none yet. The introspector has no way to know the custom name: it takes the name through `DatabaseMetadataOptions` (a new public field) or codegen skips the configured name (`kiseri.toml`, Phase 3).
  trigger: Phase 5 (codegen) or Phase 3 (the CLI reads the configured table name), whichever lands first. Kysely hides only its default migration table names too, so this matches it and is not a difference.
