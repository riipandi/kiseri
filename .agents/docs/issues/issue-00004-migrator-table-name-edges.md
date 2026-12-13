---
status: open
created: 2026-12-13T22:10:00+07:00
updated: 2026-12-13T22:10:00+07:00
summary: "Two edges of the migrator's table name: status() reports a database as migrated when another schema holds a table of that name, and the introspector hides only the default table name, not the one set with Migrator::table."
count: 2
---

# Migrator table name edges

Found while removing the Postgres test mutex (issue-00003 fix) and while writing the docsite pages of plan-00003. Both are about how the migrator's table is found by name; neither loses data.

## `status()` reads the wrong schema when another schema holds the table

- status: open
  area: kiseri/migration (`Migrator::read_status_rows`, `crates/kiseri/src/migration/migrator.rs:342`)
  summary: with no schema in the table name, the existence check accepts a table of that name in any schema (`wanted.schema.as_ref().is_none_or(..)`, `:350-356`), then reads it unqualified, so it reads the first schema of `search_path`. When the table exists in another schema but not in the current one, `status()` fails with `42P01 relation "kiseri_migration" does not exist` instead of showing every migration as pending. Reproduced on Postgres by running `status_reads_without_creating_the_table` (`crates/kiseri-postgres/tests/migration.rs`) concurrently with the other migration tests, which keep their own `kiseri_migration` in their own schemas; it failed in 4 of 5 runs without the test mutex. The mutating operations are not affected, since they create the table unqualified in the current schema.
  plan: none yet. Fix: for an unqualified name, match only the schema the connection resolves (`current_schema()` on Postgres; SQLite has none), or skip the check and map `42P01` to "no table".
  trigger: the next change to the migrator, or the first report of a `status()` failure on a database that keeps the table in several schemas.

## The introspector hides only the default migration table name

- status: open
  area: kiseri/introspection (`MIGRATION_TABLE`, `crates/kiseri/src/introspection/mod.rs:18`)
  summary: `get_tables` leaves out `kiseri_migration`, a constant, unless `with_internal_tables` is set (`sqlite_introspector.rs:52`, `postgres_introspector.rs:94`). A migrator configured with `Migrator::table("schema_history")` keeps a table the introspector lists as an ordinary user table, so Phase 5's codegen would emit a model for it. `Migrator::status` itself reads with `with_internal_tables: true`, so it is unaffected.
  plan: none yet. The introspector has no way to know the custom name: it takes the name through `DatabaseMetadataOptions` (a new public field) or codegen skips the configured name (`kiseri.toml`, Phase 3).
  trigger: Phase 5 (codegen) or Phase 3 (the CLI reads the configured table name), whichever lands first.
