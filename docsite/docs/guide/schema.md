---
title: Schema builders
description: Create, alter, and drop tables and indexes from Rust, read a database's tables and columns, and see the SQL each builder compiles to on SQLite and Postgres.
---

# Schema builders

:::warning Unreleased
The schema builders work in the repository on SQLite and Postgres. Nothing is released yet: the crates on crates.io (0.0.0) have no API, so you need a [git dependency or a local checkout](/guide/installation#try-the-library). Names and signatures can change before v0.1.0.
:::

`db.schema()` starts the statements that change a database's structure: `create_table`, `alter_table`, `drop_table`, `create_index`, and `drop_index`. They work like the query builders. A builder takes `self` and returns the next one, `compile()` gives the SQL, and `execute()` runs it.

The snippets run inside an `async fn` that returns `kiseri::Result<()>`, on an in-memory SQLite database. A snippet that shows Postgres says so. To change a schema as part of a release, put these calls in a [migration](/guide/migrations).

```rust
use kiseri::Kiseri;
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory()?));
```

## Create a table

`create_table` takes the table name. Each column is `add_column(name, data_type)`, or `add_column_with(name, data_type, |column| ...)` when it needs options such as `primary_key`, `not_null`, `unique`, or `references`. The closure takes a column builder and returns it.

```rust
use kiseri::operation_node::OnModifyForeignAction;

db.schema()
    .create_table("house")
    .add_column_with("id", "integer", |column| column.primary_key())
    .add_column_with("name", "text", |column| column.not_null().unique())
    .execute()
    .await?;

db.schema()
    .create_table("wizard")
    .if_not_exists()
    .add_column_with("id", "integer", |column| column.primary_key())
    .add_column_with("first_name", "text", |column| column.not_null())
    .add_column_with("last_name", "text", |column| column.not_null())
    .add_column_with("house_id", "integer", |column| {
        column.references("house.id").on_delete(OnModifyForeignAction::SetNull)
    })
    .add_column_with("wand", "text", |column| column.default_to("Holly and phoenix feather"))
    .execute()
    .await?;
```

`references` takes `table.column`. `on_delete` and `on_update` take an `OnModifyForeignAction` (`Cascade`, `NoAction`, `Restrict`, `SetDefault`, `SetNull`) and only make sense after `references`. Without it, `compile()` returns `Error::InvalidColumnDefinition`.

Table-level constraints are `add_primary_key_constraint`, `add_unique_constraint`, `add_check_constraint`, and `add_foreign_key_constraint`. Each takes a constraint name first, and each has a `_with` variant that takes a closure for options such as `deferrable`. A column builder also has `generated_always_as`, `generated_always_as_identity`, `generated_by_default_as_identity`, `stored`, `check`, and `auto_increment`. `create_table` itself takes `temporary`, `on_commit`, and `as_`, which creates the table from a `select`.

## See the SQL

`compile()` returns the SQL without running it, so you can look at what a builder makes. Postgres and SQLite differ in small ways, and a `compile_only()` dialect shows both. This one prints the Postgres form:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;
use kiseri::sql;

let pg = Kiseri::new(PostgresDialect::compile_only());

let query = pg
    .schema()
    .create_table("spell")
    .add_column_with("id", "bigserial", |column| column.primary_key())
    .add_column_with("name", "varchar(255)", |column| column.not_null())
    .add_column_with("wizard_id", "integer", |column| column.references("wizard.id"))
    .add_column_with("learned_at", "timestamptz", |column| {
        column.default_to(sql::raw("now()")).not_null()
    })
    .add_unique_constraint("spell_name_wizard_unique", ["name", "wizard_id"])
    .compile()?;

println!("{}", query.sql);
```

```text
create table "spell" ("id" bigserial primary key, "name" varchar(255) not null, "wizard_id" integer references "wizard" ("id"), "learned_at" timestamptz default now() not null, constraint "spell_name_wizard_unique" unique ("name", "wizard_id"))
```

Identifiers are always quoted. The parameter list of a schema statement is always empty, because a database does not bind parameters in DDL. A value goes into the SQL text, which matters for [defaults](#defaults).

## Data types

A data type is text from a fixed list: `integer`, `bigint`, `smallint`, `text`, `varchar(255)`, `char(2)`, `boolean`, `real`, `numeric(10, 2)`, `date`, `time`, `timestamp`, `timestamptz`, `serial`, `bigserial`, `uuid`, `json`, `jsonb`, `blob`, `bytea`, and the Postgres range types such as `int4range`. Types that take a size accept `(n)`, and `decimal` and `numeric` accept `(precision, scale)`.

Any other text is not written into the SQL. `compile()` returns `Error::InvalidDataType`, which catches a typo before the database does:

```rust
let error = db
    .schema()
    .create_table("owl")
    .add_column("id", "intger")
    .compile()
    .unwrap_err();
println!("{error}");
```

```text
invalid data type `intger`
```

A type that is not on the list goes in as an expression, which is your statement that the text is safe:

```rust
use kiseri::sql;

let query = pg
    .schema()
    .create_table("owl")
    .add_column("flight", sql::raw("int4range"))
    .compile()?;

println!("{}", query.sql);
```

```text
create table "owl" ("flight" int4range)
```

## Defaults

`default_to` writes the value into the SQL, because a `default` clause cannot take a parameter. Numbers and booleans are written as they are. Text is quoted and escaped for the dialect: SQLite doubles `'`, and Postgres writes an `E'...'` string with `\` and `'` doubled, which is correct whatever `standard_conforming_strings` is set to.

```text
-- SQLite
create table "wizard" ("wand" text default 'Holly and phoenix feather')

-- Postgres
create table "wizard" ("wand" text default E'Holly and phoenix feather')
```

Bytes and a float that is not a finite number are not accepted: `compile()` returns `Error::InvalidImmediateValue`. A default that calls a function, such as `now()`, is an expression: `default_to(sql::raw("now()"))`.

## Alter a table

`alter_table` takes the table name, and each method adds one change. `add_column`, `rename_column`, `drop_column`, and `rename_to` run on both databases:

```rust
db.schema().alter_table("wizard").add_column("owl", "text").execute().await?;
db.schema().alter_table("wizard").rename_column("owl", "pet").execute().await?;
db.schema().alter_table("wizard").drop_column("pet").execute().await?;
db.schema().alter_table("wizard").rename_to("student").execute().await?;
```

Postgres runs more of `alter table` than SQLite does. These two compile for both dialects, but SQLite rejects them when they run, since it has no `alter column` and cannot add a constraint to an existing table. This snippet compiles for Postgres:

```rust
use kiseri::operation_node::OnModifyForeignAction;

let query = pg
    .schema()
    .alter_table("wizard")
    .alter_column("last_name", |column| column.set_data_type("varchar(40)"))
    .compile()?;
println!("{}", query.sql);

let query = pg
    .schema()
    .alter_table("wizard")
    .add_foreign_key_constraint("wizard_house_fk", ["house_id"], "house", ["id"])
    .on_delete(OnModifyForeignAction::Cascade)
    .compile()?;
println!("{}", query.sql);
```

```text
alter table "wizard" alter column "last_name" type varchar(40)
alter table "wizard" add constraint "wizard_house_fk" foreign key ("house_id") references "house" ("id") on delete cascade
```

`alter_column` takes a closure with `set_data_type`, `set_default`, `drop_default`, `set_not_null`, and `drop_not_null`. The constraint methods are `add_unique_constraint`, `add_check_constraint`, `add_primary_key_constraint`, `add_foreign_key_constraint`, `drop_constraint`, and `rename_constraint`. Chaining two `add_column` calls writes one statement with two clauses, which Postgres accepts and SQLite rejects, so on SQLite run one change per statement.

## Indexes

```rust
db.schema()
    .create_index("student_last_name_idx")
    .on("student")
    .columns(["last_name", "first_name"])
    .execute()
    .await?;

db.schema()
    .drop_index("student_last_name_idx")
    .if_exists()
    .execute()
    .await?;
```

`create_index` also has `unique`, `if_not_exists`, `nulls_not_distinct`, `column_expr` for an expression, `using` for an index type on Postgres, and `and_where` for a partial index. The condition of `and_where` is written into the SQL, like a default:

```rust
let query = pg
    .schema()
    .create_index("wizard_wand_idx")
    .if_not_exists()
    .unique()
    .on("wizard")
    .column("wand")
    .and_where("wand", "is not", sql::raw("null"))
    .compile()?;
println!("{}", query.sql);
```

```text
create unique index if not exists "wizard_wand_idx" on "wizard" ("wand") where "wand" is not null
```

`drop_index` takes `if_exists` and `cascade`. Postgres creates an index without blocking writes with `create index concurrently`, which the builder does not write. Run that statement from a [migration that opts out of its transaction](/guide/migrations#statements-that-cannot-run-in-a-transaction).

## Drop a table

```rust
db.schema().drop_table("student").if_exists().execute().await?;
```

`drop_table` takes `if_exists`, `cascade`, and `temporary`.

## In a transaction

`schema()` is on the transaction handle as well, so DDL joins the transaction. Both SQLite and Postgres roll DDL back with it:

```rust
use kiseri::Error;

db.transaction(async |trx| {
    trx.schema()
        .create_table("artifact")
        .add_column_with("id", "integer", |column| column.primary_key())
        .add_column("name", "text")
        .execute()
        .await?;
    Ok::<_, Error>(())
})
.await?;
```

## Read the schema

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

`get_tables()` leaves out the migrator's own table (`kiseri_migration`) and SQLite's internal `sqlite_` tables. `get_tables_with(DatabaseMetadataOptions { with_internal_tables: true, ..Default::default() })` includes them. The call runs through whichever handle you call it on, so `trx.introspection()` sees the uncommitted changes of a transaction.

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

## What is not here yet

The builders cover tables and indexes. Views, schemas, custom types, and comments are on the [roadmap](/guide/roadmap); until then, run that SQL from a migration as a raw statement. MySQL and SQL Server only options are left out.
