---
title: Tables
description: Create, alter, and drop tables, choose data types and defaults, see the SQL each builder compiles to, and run DDL in a transaction.
---

# Tables

The snippets use the `db` of [the overview](/guide/schema), an in-memory SQLite database, and run inside an `async fn` that returns `kiseri::Result<()>`.

## Create a table

`create_table` takes the table name. Each column is `add_column(name, data_type)`, or `add_column_with(name, data_type, |col| ...)` when it needs options such as `primary_key`, `not_null`, `unique`, or `references`. The closure takes a column builder and returns it.

```rust
use kiseri::operation_node::OnModifyForeignAction;

db.schema()
    .create_table("house")
    .add_column_with("id", "integer", |col| col.primary_key())
    .add_column_with("name", "text", |col| col.not_null().unique())
    .execute()
    .await?;

db.schema()
    .create_table("wizard")
    .if_not_exists()
    .add_column_with("id", "integer", |col| col.primary_key())
    .add_column_with("first_name", "text", |col| col.not_null())
    .add_column_with("last_name", "text", |col| col.not_null())
    .add_column_with("house_id", "integer", |col| {
        col.references("house.id").on_delete(OnModifyForeignAction::SetNull)
    })
    .add_column_with("wand", "text", |col| col.default_to("Holly and phoenix feather"))
    .execute()
    .await?;
```

`references` takes `table.column`. `on_delete` and `on_update` take an `OnModifyForeignAction` (`Cascade`, `NoAction`, `Restrict`, `SetDefault`, `SetNull`) and only make sense after `references`. Without it, `compile()` returns `Error::InvalidColumnDefinition`. DuckDB runs `Restrict` and `NoAction` only: the other three return `Error::UnsupportedClause`.

Table-level constraints are `add_primary_key_constraint`, `add_unique_constraint`, `add_check_constraint`, and `add_foreign_key_constraint`. Each takes a constraint name first. The primary key, unique, and foreign key constraints have a `_with` variant that takes a closure for options such as `deferrable`; `add_check_constraint` takes the name and an expression, such as `sql::raw("year > 0")`. A column builder also has `generated_always_as`, `generated_always_as_identity`, `generated_by_default_as_identity`, `stored`, `check`, and `auto_increment`. `create_table` itself takes `temporary`, `on_commit`, and `as_`, which creates the table from a `select`.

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
    .add_column_with("id", "bigserial", |col| col.primary_key())
    .add_column_with("name", "varchar(255)", |col| col.not_null())
    .add_column_with("wizard_id", "integer", |col| col.references("wizard.id"))
    .add_column_with("learned_at", "timestamptz", |col| {
        col.default_to(sql::raw("now()")).not_null()
    })
    .add_unique_constraint("spell_name_wizard_unique", ["name", "wizard_id"])
    .compile()?;

println!("{}", query.sql);
```

```text
create table "spell" ("id" bigserial primary key, "name" varchar(255) not null, "wizard_id" integer references "wizard" ("id"), "learned_at" timestamptz default now() not null, constraint "spell_name_wizard_unique" unique ("name", "wizard_id"))
```

Identifiers are always quoted. The parameter list of a schema statement is always empty, because a database does not bind parameters in DDL. A value goes into the SQL text, which matters for [defaults](#defaults). `check`, `generated_always_as`, `add_check_constraint`, `modify_front`, and `modify_end` write their values the same way. A list of values in those clauses is `Error::InvalidImmediateValue`.

## Data types

A data type is text from a fixed list: `integer`, `int2`, `int4`, `int8`, `smallint`, `bigint`, `real`, `double precision`, `float4`, `float8`, `decimal`, `numeric`, `boolean`, `text`, `varchar`, `char`, `binary`, `varbinary`, `bytea`, `blob`, `date`, `time`, `timetz`, `timestamp`, `timestamptz`, `datetime`, `datetime2`, `serial`, `bigserial`, `uuid`, `json`, `jsonb`, and the Postgres range types `int4range`, `int8range`, `numrange`, `tsrange`, `tstzrange`, and `daterange`, each with a matching multirange type (`int4multirange` and so on). `varchar`, `char`, `binary`, `varbinary`, `time`, `timetz`, `timestamp`, `timestamptz`, `datetime`, and `datetime2` accept a size, as in `varchar(255)`, and `decimal` and `numeric` accept `(precision, scale)`, as in `numeric(10, 2)`.

MySQL's own types, such as `tinyint`, `mediumint`, `longtext`, and `enum`, are not on the list either, and neither is a type with `unsigned` in its text: for an unsigned integer, keep the base type and call `unsigned()` on the column ([MySQL columns](#mysql-columns)). Any other text is not written into the SQL. `compile()` returns `Error::InvalidDataType`, which catches a typo before the database does:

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

`default_to` writes the value into the SQL, because a `default` clause cannot take a parameter. Numbers and booleans are written as they are. Text is quoted and escaped for the dialect: SQLite doubles `'`, Postgres writes an `E'...'` string with `\` and `'` doubled, which is correct whatever `standard_conforming_strings` is set to, and MySQL doubles `\` and `'`, which is correct because the driver takes `NO_BACKSLASH_ESCAPES` out of the session's `sql_mode`. MySQL accepts a literal default on `varchar` and `char` columns, and refuses one on `text` and `blob`.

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
    .alter_column("last_name", |col| col.set_data_type("varchar(40)"))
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

## MySQL columns {#mysql-columns}

MySQL changes a column with `modify_column`, which redefines it, where Postgres and SQLite use `alter_column`. The column keeps only the options that you give: one that you leave out is gone from the column, so write `not_null` again if it should stay. `modify_column(name, type)` has no options, and `modify_column_with(name, type, build)` takes a closure, as `add_column_with` does. `unsigned()` adds `unsigned` after the type, and `auto_increment()` marks the key. This snippet compiles for MySQL with a `compile_only()` dialect and runs nothing:

```rust
use kiseri::Kiseri;
use kiseri_mysql::MysqlDialect;

let my = Kiseri::new(MysqlDialect::compile_only());

let create = my
    .schema()
    .create_table("spell")
    .add_column_with("id", "bigint", |col| col.unsigned().not_null().primary_key().auto_increment())
    .compile()?;
println!("{}", create.sql);

let modify = my
    .schema()
    .alter_table("wizard")
    .modify_column_with("last_name", "varchar(255)", |col| col.not_null())
    .compile()?;
println!("{}", modify.sql);
```

```text
create table `spell` (`id` bigint unsigned not null primary key auto_increment)
alter table `wizard` modify column `last_name` varchar(255) not null
```

SQLite and Postgres refuse `modify_column` and `unsigned` with `UnsupportedClause`. `add_index` on `alter_table` is on the [Indexes](/guide/schema/indexes#mysql-indexes) page.

## SQL Server columns {#mssql-columns}

T-SQL has no `text`, `boolean`, or `uuid` column type, so the compiler maps a portable name when it writes a column: `boolean` to `bit`, `uuid` to `uniqueidentifier`, `text` and `json` to `nvarchar(max)`, `timestamp` to `datetime2`, and `timestamptz` to `datetimeoffset`. `nvarchar(n)`, `nvarchar(max)`, `varchar(max)`, `bit`, `uniqueidentifier`, `datetime2`, and `datetimeoffset` are on the list of types. `generated_always_as_identity()`, `generated_by_default_as_identity()`, `unsigned()`, and `stored()` on a generated column return `Error::UnsupportedClause`; an identity column is `sql::raw("int identity")`. `if_not_exists()` on `create_table` and `create_index` is refused too. `alter_table` writes `add [col] type` and `alter column [col] type`, with no `column` and no `type` keyword. See [SQL Server](/guide/drivers/official/mssql#schema).

## ClickHouse columns {#clickhouse-columns}

A ClickHouse column takes no null unless its type is `Nullable(..)`, as in `sql::raw("Nullable(String)")`, and a primary key is not unique. The compiler writes `uuid`, `json`, and `timestamp` as `UUID`, `JSON`, and `DateTime64(6)`. `unique()`, `references()`, `auto_increment()`, the identity columns, and `stored()` return `Error::UnsupportedClause`. The engine goes in `modify_end`: see [Create a table](/guide/drivers/official/clickhouse#tables).

## DuckDB columns {#duckdb-columns}

DuckDB has no auto-increment column. `auto_increment()`, `generated_always_as_identity()`, `generated_by_default_as_identity()`, and `stored()` on a generated column return `Error::UnsupportedClause` from `compile()` on DuckDB, and the other dialects write them as before. A generated column is virtual there: `generated_always_as(expr)` runs. A key comes from a sequence you create with raw SQL and a column that defaults to `nextval`: see [Keys from a sequence](/guide/drivers/official/duckdb#sequence-key).

## Drop a table

```rust
db.schema().drop_table("student").if_exists().execute().await?;
```

`drop_table` takes `if_exists`, `cascade`, and `temporary`.

## In a transaction

`schema()` is on the transaction handle as well, so DDL joins the transaction. SQLite, Postgres, SQL Server, and DuckDB roll DDL back with it. MySQL does not: each DDL statement commits at once, and with it the transaction it ran in, so a failure later in the closure leaves the table behind:

```rust
use kiseri::Error;

db.transaction().execute(async |trx| {
    trx.schema()
        .create_table("artifact")
        .add_column_with("id", "integer", |col| col.primary_key())
        .add_column("name", "text")
        .execute()
        .await?;
    Ok::<_, Error>(())
})
.await?;
```
