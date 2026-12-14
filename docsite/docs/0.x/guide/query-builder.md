---
title: Query builder
description: Build select, insert, update, and delete queries, compile them to SQL with bound parameters, and run them on SQLite or Postgres.
---

# Query builder

:::warning Unreleased
The builder, the dialects for SQLite and Postgres, and the drivers that run a query on SQLite or Postgres exist in the repository. None of this is released until v0.1.0. The crates on crates.io (0.0.0) have no API, so to try it you need a [local checkout](/guide/installation#try-the-library). Names and signatures can change before the first release that ships it.
:::

A query is a method chain that reads like the SQL it produces. You pick a dialect once, build the query, and call `compile()`. The snippets on this page use `compile_only()`, a dialect without a driver, so they show the SQL without needing a database. A dialect comes from the crate of its database (`kiseri_postgres::PostgresDialect`, `kiseri_sqlite::SqliteDialect`); depend on it with `default-features = false` to skip the driver, as [Drivers](/guide/drivers#compile-only-use-without-the-driver) shows. To run a query, give the dialect a driver: see [Running queries](/guide/running-queries).

```rust {10}
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("wizard as w")
    .inner_join("house as h", "h.id", "w.house_id")
    .select(["w.first_name", "h.name as house"])
    .and_where("h.name", "=", "Gryffindor")
    .order_by("w.first_name")
    .compile()?;

println!("{}", query.sql);
println!("{:?}", query.parameters);
```

It prints the SQL and the parameters. The house name travels as the parameter `$1` and never appears in the SQL text:

```text
select "w"."first_name", "h"."name" as "house" from "wizard" as "w" inner join "house" as "h" on "h"."id" = "w"."house_id" where "h"."name" = $1 order by "w"."first_name"
[Text("Gryffindor")]
```

`compile()` returns a `CompiledQuery`: its `sql` field is the text, `parameters` is the list of values in placeholder order, and the tree the SQL came from is kept in `query` for inspection.

## One query, two dialects

The query tree is the same for every dialect. The dialect decides the placeholder style. With `SqliteDialect::compile_only()` the same chain gives `?` instead of `$1`:

```rust
use kiseri::Kiseri;
use kiseri_sqlite::SqliteDialect;

let db = Kiseri::new(SqliteDialect::compile_only());

let query = db
    .select_from("wizard as w")
    .inner_join("house as h", "h.id", "w.house_id")
    .select(["w.first_name", "h.name as house"])
    .and_where("h.name", "=", "Gryffindor")
    .order_by("w.first_name")
    .compile()?;

println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
select "w"."first_name", "h"."name" as "house" from "wizard" as "w" inner join "house" as "h" on "h"."id" = "w"."house_id" where "h"."name" = ? order by "w"."first_name"
[Text("Gryffindor")]
```

## Insert, update, and delete

`insert_into`, `update_table`, and `delete_from` start the other statements. Every value is bound:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let insert = db
    .insert_into("wizard")
    .values([("first_name", "Hermione".into()), ("last_name", "Granger".into())])
    .returning("id")
    .compile()?;

let update = db
    .update_table("wizard")
    .set("house_id", 1)
    .and_where("last_name", "=", "Potter")
    .compile()?;

let delete = db.delete_from("spell").and_where("wizard_id", "=", 7).compile()?;

for query in [insert, update, delete] {
    println!("{}", query.sql);
    println!("{:?}", query.parameters);
}
```

```text
insert into "wizard" ("first_name", "last_name") values ($1, $2) returning "id"
[Text("Hermione"), Text("Granger")]
update "wizard" set "house_id" = $1 where "last_name" = $2
[I64(1), Text("Potter")]
delete from "spell" where "wizard_id" = $1
[I64(7)]
```

Select queries also take `select_all`, `distinct`, `left_join` and the other joins, `group_by`, `having`, `limit`, and `offset`.

## Why `and_where`

The filter method of the select, update, and delete builders is `and_where`, not `where`:

- **`where` is a Rust keyword.** It cannot be a method name, and `where_` with a trailing underscore reads awkwardly.
- **The name says what chaining does.** A second call joins with `and`, so `.and_where("last_name", "=", "Potter").and_where("age", ">", 17)` produces `where "last_name" = $1 and "age" > $2`.
- **`having` keeps its name**, because it is not a keyword. Its calls join with `and` the same way.
- **There is no `or_where`.** For `or`, group the conditions in a closure with `and_where_expr` and `eb.or`:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("wizard")
    .select(["first_name"])
    .and_where_expr(|eb| eb.or([eb.cmp("year", "=", 4), eb.cmp("last_name", "=", "Diggory")]))
    .compile()?;
println!("{}", query.sql);
```

```text
select "first_name" from "wizard" where ("year" = $1 or "last_name" = $2)
```

SeaQuery uses the same `and_where` name. Kysely, which Kiseri takes its shape from, calls the method `where`.

## Errors surface from `compile()`

The builder methods never fail, so a chain stays a chain. A mistake in the input, such as an operator that does not exist, a reference that cannot be parsed, or a `select` with nothing selected, is kept and returned by `compile()` as an `Error`. The first mistake wins:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let error = db
    .select_from("wizard")
    .select_all()
    .and_where("house_id", "~~", 1) // [!code error]
    .compile()
    .unwrap_err();
println!("{error}");
println!("{error:?}");

let error = db.select_from("wizard").compile().unwrap_err();
println!("{error}");
```

```text
invalid operator `~~`
InvalidOperator { operator: "~~" }
select from `wizard` has no selection
```

## Raw SQL

Raw SQL stays available behind a name that says it is raw. `sql::raw` puts text into the query as written, so it accepts only a string literal. A `String` does not compile. Text built at runtime needs an explicit `AssertSqlSafe`, which is your promise that it holds no input from a user:

```rust {15,19}
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;
use kiseri::sql::{self, AssertSqlSafe};

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("spell")
    .select(["name"])
    .and_where("created_at", "<", sql::raw("now()"))
    .order_by(sql::raw("random()"))
    .compile()?;
println!("{}", query.sql);

let column = String::from("name");
let query = db
    .select_from("spell")
    .select(["id"])
    .order_by(sql::raw(AssertSqlSafe(format!("lower({column})"))))
    .compile()?;
println!("{}", query.sql);
```

```text
select "name" from "spell" where "created_at" < now() order by random()
select "id" from "spell" order by lower(name)
```

The other `sql` helpers follow the usual rules: `sql::val` binds a value, and `sql::id`, `sql::ref_`, and `sql::table` quote names.

## Running queries

The same builders run the query once the dialect has a driver. `compile()` gives the SQL and the parameters, and `execute()` sends them to the database and returns the rows. [Running queries](/guide/running-queries) covers the execute methods, reading rows, `#[derive(FromRow)]`, and streams. [Transactions](/guide/transactions), [drivers](/guide/drivers), [errors](/guide/operations/errors), and [cancellation](/guide/operations/cancellation) have their own pages.
