---
title: Selects, subqueries, and set operations
description: Subqueries and aliased expressions, distinct on and row locks, union and the other set operations, and common table expressions.
---

# Selects, subqueries, and set operations

The parts of a select beyond columns and filters, in the [query builder](/guide/query-builder): subqueries, `distinct_on` and row locks, set operations, and common table expressions. Each snippet uses `compile_only()`, so it shows the SQL without a database.

## Subqueries and aliased expressions

`as_` gives a subquery, raw SQL, or any other expression an alias. The result goes where a column or a table goes. `select_expr` takes a closure that returns aliased expressions for the select list, and it receives the expression builder, so `eb.select_from` starts a subquery. Selections keep the order of the calls, so `select` and `select_expr` mix freely:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("wizard as w")
    .select("w.first_name")
    .select_expr(|eb| {
        [eb.select_from("spell as s")
            .select("s.name")
            .and_where_ref("s.wizard_id", "=", "w.id")
            .limit(1)
            .as_("first_spell")]
    })
    .and_where("w.first_name", "=", "Hermione")
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
select "w"."first_name", (select "s"."name" from "spell" as "s" where "s"."wizard_id" = "w"."id" limit $1) as "first_spell" from "wizard" as "w" where "w"."first_name" = $2
[I64(1), Text("Hermione")]
```

An aliased subquery is also a table. `select_from` and every join method take one where they take a table name:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from(
        db.select_from("spell")
            .select(["wizard_id", "name"])
            .and_where("name", "like", "Expe%")
            .as_("s"),
    )
    .inner_join(db.select_from("wizard").select(["id", "first_name"]).as_("w"), "w.id", "s.wizard_id")
    .select(["w.first_name", "s.name as spell"])
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
select "w"."first_name", "s"."name" as "spell" from (select "wizard_id", "name" from "spell" where "name" like $1) as "s" inner join (select "id", "first_name" from "wizard") as "w" on "w"."id" = "s"."wizard_id"
[Text("Expe%")]
```

The alias is quoted as an identifier, so it cannot carry SQL, and an empty alias is an error that `compile()` returns. A query with no `from` clause starts with `select_no_from`, which takes the same closure as `select_expr`.

## Distinct on and row locks

`distinct_on` keeps the first row of each group, as Postgres reads the `order by`. The row locks `for_update`, `for_share`, `for_no_key_update`, and `for_key_share` lock the rows a select returns, and `skip_locked` or `no_wait` says what to do with a locked one. The lock strength is written before `nowait` or `skip locked`, whatever order you call them in. The `of table` list is not built: a lock covers every table in the query. SQLite has neither feature, so its compiler refuses them with `UnsupportedClause`:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let first = db
    .select_from("wizard")
    .select(["house_id", "first_name"])
    .distinct_on(["house_id"])
    .order_by("house_id")
    .order_by("year")
    .compile()?;
let locked = db
    .select_from("spell")
    .select("name")
    .and_where("id", "=", 1)
    .for_update()
    .skip_locked()
    .compile()?;
println!("{}", first.sql);
println!("{}", locked.sql);
```

```text
select distinct on ("house_id") "house_id", "first_name" from "wizard" order by "house_id", "year"
select "name" from "spell" where "id" = $1 for update skip locked
```

## Set operations

`union`, `union_all`, `intersect`, `intersect_all`, `except`, and `except_all` combine a select with another query. They are written after the `having` clause, so an `order_by`, `limit`, or `offset` that follows applies to the combined result, not to the first query:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("wizard")
    .select("first_name as name")
    .union(db.select_from("house").select("name"))
    .except(db.select_from("spell").select("name"))
    .order_by("name")
    .limit(5)
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
select "first_name" as "name" from "wizard" union select "name" from "house" except select "name" from "spell" order by "name" limit $1
[I64(5)]
```

The operand is a query. A call takes one, an array or `Vec` of them (one operation each), or a closure that gets the `ExpressionBuilder` and returns either. A query with its own `order by` and `limit` needs parentheses around it, and `eb.parens` writes them. The closure's parameter needs its type, as in the second snippet:

```rust
use kiseri::{ExpressionBuilder, Kiseri};
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("house")
    .select("name")
    .union(|eb: &ExpressionBuilder| {
        eb.parens(eb.select_from("spell").select("name").order_by("name").limit(2))
    })
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
select "name" from "house" union (select "name" from "spell" order by "name" limit $1)
[I64(2)]
```

SQLite has no `intersect all` or `except all`, and it does not accept a parenthesized operand, so `compile()` returns `Error::UnsupportedClause` for them there instead of sending SQL that the database would reject.

## Common table expressions

`with` on `db` (or `trx`) adds a common table expression and returns a creator that carries the clause, so the `select_from`, `select_no_from`, `insert_into`, `update_table`, and `delete_from` that follow start with it. The name is a table name, and it can carry its columns in parentheses. The query is a select. Call `with` again for the next expression, which can read the ones before it. `with_materialized` and `with_not_materialized` write `as materialized` and `as not materialized`; both databases accept them (SQLite from version 3.35):

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .with(
        "gryffindors",
        db.select_from("wizard")
            .select(["id", "first_name"])
            .and_where("house_id", "=", 1),
    )
    .with_materialized(
        "seniors(id)",
        db.select_from("wizard").select("id").and_where("year", ">", 4),
    )
    .select_from("gryffindors")
    .inner_join("seniors", "seniors.id", "gryffindors.id")
    .select("gryffindors.first_name")
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
with "gryffindors" as (select "id", "first_name" from "wizard" where "house_id" = $1), "seniors"("id") as materialized (select "id" from "wizard" where "year" > $2) select "gryffindors"."first_name" from "gryffindors" inner join "seniors" on "seniors"."id" = "gryffindors"."id"
[I64(1), I64(4)]
```

`with_recursive` lets the query read the table it defines. Any call to `with_recursive` writes `with recursive` for the whole clause, which differs from Kysely, where only the first call decides:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .with_recursive(
        "counting(n)",
        db.select_no_from(|eb| [eb.lit(1).as_("n")]).union_all(
            db.select_from("counting")
                .select_expr(|eb| [eb.cmp("n", "+", 1).as_("n")])
                .and_where("n", "<", 5),
        ),
    )
    .select_from("counting")
    .select("n")
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
with recursive "counting"("n") as (select 1 as "n" union all select "n" + $1 as "n" from "counting" where "n" < $2) select "n" from "counting"
[I64(1), I64(5)]
```

The name is quoted as an identifier, never written as SQL. A malformed one (an empty name, a column list that is not closed, an empty column) is an `InvalidReference` error from `compile()`. A common table expression holds a select; an insert, update, or delete inside one is not built yet.
