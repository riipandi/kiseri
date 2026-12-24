---
title: Read the schema
description: List the tables, views, and columns of a database with introspection, and hide the migration table.
---

# Read the schema

The snippets use the `db` of [the overview](/guide/schema) and the tables of [Tables](/guide/schema/tables), and run inside an `async fn` that returns `kiseri::Result<()>`.

`db.introspection()` reads what a database holds. `get_tables()` returns each table and view with its columns, and `get_schemas()` lists the schemas of a database that has them.

```rust
for table in db.introspection().get_tables().await? {
    println!("{} (view: {})", table.name, table.is_view);
    for column in &table.columns {
        println!("  {} {} nullable={}", column.name, column.data_type, column.is_nullable);
    }
}
```

On SQLite it prints:

```text
artifact (view: false)
  id INTEGER nullable=true
  name TEXT nullable=true
house (view: false)
  id INTEGER nullable=true
  name TEXT nullable=false
```

A column carries `name`, `data_type`, `data_type_schema`, `is_nullable`, `is_auto_incrementing`, `has_default_value`, and `comment`. The type is the name the database reports, so Postgres says `int4` where you wrote `integer`. A table carries `name`, `schema`, `is_view`, `is_foreign`, and `columns`.

On MySQL a table's `schema` is the database the connection uses, and `get_schemas()` lists every database of the server.

On SQL Server the introspector reads `sys.schemas`, `sys.objects`, `sys.columns`, and `sys.types`. It leaves out `sys`, `INFORMATION_SCHEMA`, `guest`, and the `db_*` roles, an identity column is auto-incrementing with no default value, and `has_default_value` means a default constraint.

On ClickHouse a schema is a database, and `get_tables()` reads the current one. A type is ClickHouse's full text, such as `Nullable(String)`. The `.inner` tables behind a materialized view and the migrator's lock table are left out.

On DuckDB the introspector reads `duckdb_columns()`, so a type comes back upper case (`INTEGER`, `DECIMAL(10,2)`), a column whose default calls `nextval(..)` is auto-incrementing with no default value, and the migrator's table is hidden whatever the case of its name.

`get_tables()` leaves out the migrator's own table (`kiseri_migration`) and SQLite's internal `sqlite_` tables. `get_tables_with(DatabaseMetadataOptions { with_internal_tables: true, ..Default::default() })` includes the migrator's table; the `sqlite_` tables stay out either way. The call runs through whichever handle you call it on, so `trx.introspection()` sees the uncommitted changes of a transaction.

If you renamed the migrator's table with `.table(...)`, tell the introspector the same name through `migration_table`, or it lists that table like any other. It takes `table` or `schema.table`, as `.table(...)` does:

```rust
use kiseri::introspection::DatabaseMetadataOptions;

db.schema().create_table("spell_log").add_column("name", "text").execute().await?;
db.schema().create_table("wizard").add_column("name", "text").execute().await?;

let options = DatabaseMetadataOptions {
    migration_table: Some("spell_log".to_owned()),
    ..Default::default()
};
for table in db.introspection().get_tables_with(options).await? {
    println!("{}", table.name);
}
```

`spell_log` is left out and `wizard` is listed. With `migration_table` set, `kiseri_migration` is no longer hidden, so a table of that name shows. On Postgres a name without a schema hides that table in every schema, and `schema.table` hides it in that schema only. SQLite has no schemas: `main.spell_log` hides `spell_log`, and any other schema name hides nothing. `with_internal_tables: true` lists every table whatever `migration_table` says. A name that is empty or has more than two parts gives `Error::InvalidReference`.
