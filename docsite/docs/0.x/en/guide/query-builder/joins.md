---
title: Joins
description: Join tables with inner, left, right, full, cross, and lateral joins, several conditions per join, and update from and delete using.
---

# Joins

Every join method of the [query builder](/guide/query-builder), with the SQL it compiles to. Each snippet uses `compile_only()`, so it shows the SQL without a database.

## Joins

`inner_join`, `left_join`, `right_join`, and `full_join` take a table and two columns to compare, and `cross_join` takes a table. For more than one condition, `inner_join_on`, `left_join_on`, `right_join_on`, and `full_join_on` take a closure instead. Its `JoinBuilder` has `on(lhs, op, rhs)` for a value, `on_ref(lhs, op, rhs)` for a column, `on_expr(|eb| ..)` for an expression built like an `and_where_expr`, and `on_true()`. Each call is joined to the earlier ones with `and`:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("wizard as w")
    .left_join_on("house as h", |join| {
        join.on_ref("h.id", "=", "w.house_id")
            .on("h.name", "in", ["Gryffindor", "Hufflepuff"])
            .on_expr(|eb| eb.or([eb.cmp("w.year", ">=", 5), eb.cmp("w.last_name", "=", "Diggory")]))
    })
    .select(["w.first_name", "h.name as house"])
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
select "w"."first_name", "h"."name" as "house" from "wizard" as "w" left join "house" as "h" on "h"."id" = "w"."house_id" and "h"."name" in ($1, $2) and ("w"."year" >= $3 or "w"."last_name" = $4)
[Text("Gryffindor"), Text("Hufflepuff"), I64(5), Text("Diggory")]
```

A closure that adds no condition is an error that `compile()` returns, where Kysely writes a join with no `on`. The table of every join method can be an aliased subquery, as shown in [Subqueries and aliased expressions](/guide/query-builder/select#subqueries-and-aliased-expressions).

### Lateral joins

`inner_join_lateral` and `left_join_lateral` take a table and the same closure, and `cross_join_lateral` takes a table. The joined subquery can read the tables before it, so it can pick the first row of each group, which a plain join cannot. A lateral join with nothing to match on uses `on_true()`:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("house as h")
    .inner_join_lateral(
        db.select_from("wizard")
            .select("first_name")
            .and_where_ref("wizard.house_id", "=", "h.id")
            .order_by("year")
            .limit(1)
            .as_("w"),
        |join| join.on_true(),
    )
    .select(["h.name as house", "w.first_name"])
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
select "h"."name" as "house", "w"."first_name" from "house" as "h" inner join lateral (select "first_name" from "wizard" where "wizard"."house_id" = "h"."id" order by "year" limit $1) as "w" on true
[I64(1)]
```

SQLite has no `lateral`, so `compile()` returns `Error::UnsupportedClause` there instead of SQL that SQLite would reject.

### Update from and delete using

`update_table(..).from(table)` reads another table in the assignments and the filter, and `delete_from(..).using(table)` does the same for a delete. A second call adds another table, and the join methods above work with either one. A join in a query with no `from` (or, in a delete, no `using`) is an error from `compile()`; the order of the calls does not matter:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let update = db
    .update_table("wizard")
    .from("house")
    .set_expr("last_name", |eb| eb.ref_("house.founder"))
    .and_where_ref("house.id", "=", "wizard.house_id")
    .and_where("wizard.first_name", "=", "Draco")
    .compile()?;
let delete = db
    .delete_from("wizard")
    .using("house")
    .and_where_ref("house.id", "=", "wizard.house_id")
    .and_where("house.name", "=", "Slytherin")
    .compile()?;
for query in [update, delete] {
    println!("{}", query.sql);
    println!("{:?}", query.parameters);
}
```

```text
update "wizard" set "last_name" = "house"."founder" from "house" where "house"."id" = "wizard"."house_id" and "wizard"."first_name" = $1
[Text("Draco")]
delete from "wizard" using "house" where "house"."id" = "wizard"."house_id" and "house"."name" = $1
[Text("Slytherin")]
```

SQLite runs `update ... from`, with joins, but has no `using` in a `delete`, so that form returns `Error::UnsupportedClause` there. On SQLite, filter with a subquery in `where` instead.
