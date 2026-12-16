---
title: Query builder
description: Build select, insert, update, and delete queries, compile them to SQL with bound parameters, and run them on SQLite or Postgres.
---

# Query builder

:::warning Unreleased
The builder, the dialects for SQLite and Postgres, and the drivers that run a query on SQLite or Postgres exist in the repository. None of this is released until v0.1.0. The crates on crates.io (0.0.0) have no API, so to try it you need a [local checkout](/guide/installation#try-the-library). Names and signatures can change before the first release that ships it.
:::

A query is a method chain that reads like the SQL it produces. You pick a dialect once, build the query, and call `compile()`. The snippets in this section use `compile_only()`, a dialect without a driver, so they show the SQL without needing a database. A dialect comes from the crate of its database (`kiseri_postgres::PostgresDialect`, `kiseri_sqlite::SqliteDialect`); depend on it with `default-features = false` to skip the driver, as [Drivers](/guide/drivers#compile-only-use-without-the-driver) shows. To run a query, give the dialect a driver: see [Running queries](/guide/running-queries).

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

## Running queries

The same builders run the query once the dialect has a driver. `compile()` gives the SQL and the parameters, and `execute()` sends them to the database and returns the rows. [Running queries](/guide/running-queries) covers the execute methods, reading rows, `#[derive(FromRow)]`, and streams. [Transactions](/guide/transactions), [drivers](/guide/drivers), [errors](/guide/operations/errors), and [cancellation](/guide/operations/cancellation) have their own pages.

## Pages in this section

| Page | Read it when |
| --- | --- |
| [Insert, update, delete, and merge](/guide/query-builder/writes) | You write rows, resolve a conflict with `on_conflict`, or merge on Postgres |
| [Joins](/guide/query-builder/joins) | You join tables, use several conditions or a lateral join, or update from and delete using |
| [Selects, subqueries, and set operations](/guide/query-builder/select) | You use a subquery, `distinct_on`, a row lock, `union` and its siblings, or a common table expression |
| [Expressions, functions, and JSON](/guide/query-builder/expressions) | You cast, compare a range, call a function or an aggregate, write a `case`, or read a JSON column |
| [Raw SQL](/guide/query-builder/raw-sql) | Nothing in the builder fits and you write a piece of SQL yourself |
