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

Select queries also take `select_all`, `distinct`, `group_by`, `having`, `limit`, and `offset`, and the [joins](#joins).

To insert the rows of a query, name the columns and give `expression` a select. It replaces `values`, and `values` replaces it. Selecting a value that is not a column goes through `select_expr` with `eb.val(..)`; a [common table expression](#common-table-expressions) can feed it too:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .with(
        "gryffindors",
        db.select_from("wizard").select("first_name").and_where("house_id", "=", 1),
    )
    .insert_into("alumnus")
    .columns("first_name")
    .expression(db.select_from("gryffindors").select("first_name"))
    .returning("id")
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
with "gryffindors" as (select "first_name" from "wizard" where "house_id" = $1) insert into "alumnus" ("first_name") select "first_name" from "gryffindors" returning "id"
[I64(1)]
```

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

A closure that adds no condition is an error that `compile()` returns, where Kysely writes a join with no `on`. The table of every join method can be an aliased subquery, as shown in [Subqueries and aliased expressions](#subqueries-and-aliased-expressions).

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

`update_table(..).from(table)` reads another table in the assignments and the filter, and `delete_from(..).using(table)` does the same for a delete. A second call adds another table, and the join methods above work after either one. A join before `from` or `using` is an error from `compile()`:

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

## Casts, ranges, and parentheses

The expression builder has `cast`, `between`, `between_symmetric`, and `parens` next to `cmp`, `and`, and `or`. The data type of `cast` is one of the column types of the [schema builders](/guide/schema/tables) as text, checked before it reaches the SQL, or an expression such as `sql::raw("int4range")`. `parens` wraps an expression once, so wrapping a second time changes nothing:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("artifact")
    .select("name")
    .select_expr(|eb| [eb.cast("price", "double precision").as_("price")])
    .and_where_expr(|eb| {
        eb.and([
            eb.between("year", 1980, 1990),
            eb.parens(eb.or([eb.cmp("location", "=", "Gringotts"), eb.cmp("location", "=", "Louvre")])),
        ])
    })
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
select "name", cast("price" as double precision) as "price" from "artifact" where ("year" between $1 and $2 and ("location" = $3 or "location" = $4))
[I64(1980), I64(1990), Text("Gringotts"), Text("Louvre")]
```

SQLite has no `between symmetric`, so `compile()` returns `Error::UnsupportedClause` there instead of SQL that SQLite would reject.

## Functions, aggregates, and case

`eb.fn_()` builds function calls (`fn` is a keyword, so it has the underscore). Outside an expression closure the same module is `db.fn_()`, for a sort key. Arguments are references, as in Kysely: a string is a column, so a value goes through `eb.val` and a literal through `eb.lit`. Several arguments of one kind go in an array, and mixed kinds go in a tuple, as in `coalesce(("nickname", eb.val("none")))`. `count`, `sum`, `avg`, `min`, `max`, and `count_all` return an `AggregateFunctionBuilder`, which takes `distinct`, `order_by` and `within_group_order_by`, `filter_where`, `filter_where_ref`, and `filter_where_expr`, `over`, and `as_`. It also stands where a column does, in `having`, `order_by`, or a comparison:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("wizard")
    .select("house_id")
    .select_expr(|eb| {
        [
            eb.fn_().count_all().as_("wizards"),
            eb.fn_().max("year").as_("last_year"),
            eb.fn_().count("id").filter_where("year", ">", 4).as_("seniors"),
            eb.fn_().coalesce(("nickname", eb.val("none"))).as_("nickname"),
        ]
    })
    .group_by("house_id")
    .having_expr(|eb| eb.cmp(eb.fn_().count_all(), ">", 1))
    .order_by((db.fn_().count_all(), "desc"))
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
select "house_id", count(*) as "wizards", max("year") as "last_year", count("id") filter(where "year" > $1) as "seniors", coalesce("nickname", $2) as "nickname" from "wizard" group by "house_id" having count(*) > $3 order by count(*) desc
[I64(4), Text("none"), I64(1)]
```

`call(name, args)` is any other function, and `agg(name, args)` is any other aggregate, such as `string_agg` with `distinct` and an `order by` inside the parentheses. A function name is written into the SQL as it is, so it must be `name` or `schema.name` made of letters, digits, and underscores. Any other name is an error that `compile()` returns, and a name that needs quoting goes through `sql::raw`:

```rust
use kiseri::{Kiseri, sql};
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("wizard")
    .select_expr(|eb| {
        [
            eb.fn_()
                .agg("string_agg", ("first_name", sql::raw("', '")))
                .distinct()
                .order_by(("first_name", "desc"))
                .as_("names"),
            eb.fn_().call("upper", ["last_name"]).as_("shout"),
        ]
    })
    .compile()?;
println!("{}", query.sql);

let bad = db
    .select_from("wizard")
    .select_expr(|eb| [eb.fn_().call("upper; drop table wizard", ["last_name"]).as_("shout")])
    .compile();
println!("{}", bad.unwrap_err());
```

```text
select string_agg(distinct "first_name", ', ' order by "first_name" desc) as "names", upper("last_name") as "shout" from "wizard"
invalid function name `upper; drop table wizard`
```

`over` makes an aggregate a window function. Its closure takes an `OverBuilder` with `partition_by` and `order_by`; `|over| over` is the empty window, `over()`. Kiseri has no frame clause (`rows between ..`), as Kysely has none; write it with `sql::raw` if you need one. `row_number`, `rank`, and the other functions that exist only as windows are `agg` calls:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("wizard")
    .select("first_name")
    .select_expr(|eb| {
        [
            eb.fn_()
                .agg("row_number", ())
                .over(|over| over.partition_by("house_id").order_by(("year", "desc")))
                .as_("place"),
            eb.fn_().sum("year").over(|over| over).as_("all_years"),
        ]
    })
    .compile()?;
println!("{}", query.sql);
```

```text
select "first_name", row_number() over(partition by "house_id" order by "year" desc) as "place", sum("year") over() as "all_years" from "wizard"
```

`eb.case()` starts a `case when .. then .. end` expression, and `eb.case_value(column)` starts the form that compares one value, `case column when .. then .. end`. The types keep the order: a `when` takes a condition after `case()` and a value after `case_value`, a `then` follows each `when`, and `else_` comes last, so a case with no `when` cannot be written. In `then` and `else_`, a number, a boolean, and `Value::Null` are written into the SQL, and text is bound. `then_ref` and `else_ref` read a column, and `then_expr` and `else_expr` take an expression or a subquery. A case is an expression, so it goes into `select_expr` with `as_`, into a function, or into a `where`:

```rust
use kiseri::{Kiseri, Value};
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("wizard")
    .select("first_name")
    .select_expr(|eb| {
        [eb.case()
            .when("year", ">=", 6)
            .then("prefect")
            .when("year", ">=", 5)
            .then("senior")
            .else_(Value::Null)
            .end()
            .as_("rank")]
    })
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);

let query = db
    .select_from("wizard")
    .select_expr(|eb| {
        [eb.fn_()
            .count(eb.case_value("house_id").when(1).then(1).end())
            .as_("gryffindors")]
    })
    .compile()?;
println!("{}", query.sql);
```

```text
select "first_name", case when "year" >= $1 then $2 when "year" >= $3 then $4 else null end as "rank" from "wizard"
[I64(6), Text("prefect"), I64(5), Text("senior")]
select count(case "house_id" when $1 then 1 end) as "gryffindors" from "wizard"
```

Aggregates with `filter(where ..)`, windows, and `order by` inside a call run on both databases. SQLite has no `within group (order by ..)` and no table wildcard argument such as `count("wizard".*)` (`count_all_from`), so `compile()` returns `Error::UnsupportedClause` there. Postgres runs them.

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

## Upserts

`on_conflict` takes a closure over an `OnConflictBuilder`. Pick the target with `column`, `columns`, `constraint`, or `expression`, then one action: `do_nothing()`, or `do_update_set()` with `set` and `set_expr` for the assignments. `eb.ref_("excluded.founder")` reads the row that was not inserted. `and_where` before an action filters the conflict target's index; after `set` it filters the update:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .insert_into("house")
    .values([("name", "Gryffindor".into()), ("founder", "Godric Gryffindor".into())])
    .on_conflict(|oc| {
        oc.column("name")
            .do_update_set()
            .set_expr("founder", |eb| eb.ref_("excluded.founder"))
            .and_where("house.founder", "!=", "Godric Gryffindor")
    })
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
insert into "house" ("name", "founder") values ($1, $2) on conflict ("name") do update set "founder" = "excluded"."founder" where "house"."founder" != $3
[Text("Gryffindor"), Text("Godric Gryffindor"), Text("Godric Gryffindor")]
```

A shape the database cannot run is an `InvalidOnConflict` error from `compile()`: two kinds of target, no action, both actions, or `do_update_set` with no assignment. `constraint("house_name_key")` writes `on conflict on constraint "house_name_key"`, which Postgres runs and SQLite refuses with `UnsupportedClause`. On SQLite, an `insert .. select .. from ..` followed by `on conflict` needs `where true` after the query, as SQLite reads the `on` as part of a join.

SQLite also has its own insert actions. `or_abort`, `or_fail`, `or_ignore`, `or_replace`, and `or_rollback` on an insert write `insert or ignore into ...`, and `replace_into` on `db` writes `replace into`. Postgres refuses them with `UnsupportedClause`:

```rust
use kiseri::Kiseri;
use kiseri_sqlite::SqliteDialect;

let db = Kiseri::new(SqliteDialect::compile_only());

let ignore = db
    .insert_into("house")
    .values([("name", "Hufflepuff".into())])
    .or_ignore()
    .compile()?;
let replace = db
    .replace_into("house")
    .values([("id", 1.into()), ("name", "Gryffindor".into())])
    .compile()?;
println!("{}", ignore.sql);
println!("{}", replace.sql);
```

```text
insert or ignore into "house" ("name") values (?)
replace into "house" ("id", "name") values (?, ?)
```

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

## Merge into

`merge_into(table)` compares a target table with a source and acts on each row by how it matched. `using` names the source and the `on` condition (`using_on` takes a closure for more than one condition). Each `when_matched`, `when_not_matched`, or `when_not_matched_by_source` starts a branch, and the `then_*` method that follows ends it, so a branch always has an action. A branch with no action does not exist in the types, and a merge with no branch at all is an `InvalidMerge` error from `compile()`.

`then_delete` and `then_do_nothing` take no argument. `then_update_set` and `then_insert_values` take a closure that adds `set(column, value)` or `set_expr(column, |eb| ..)`. A column here is a plain name, because Postgres refuses `"owl"."name"` on the left of `set`. Each `when_*` method has `_and`, `_and_ref`, and `_and_expr` forms that add a condition, as `and_where` does. `returning` and `returning_expr` read the rows the merge changed, and `execute_result` returns a `MergeResult` with `num_changed_rows`.

Only Postgres has `merge`, so the SQLite compiler returns `UnsupportedClause`. Postgres 15 added `merge` and `then_do_nothing`; Postgres 17 added `when_not_matched_by_source`, `returning`, and the function `merge_action()`. The builder writes the SQL for any version, and an older server refuses what it does not know when the query runs:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .merge_into("owl")
    .using_on("wizard", |on| {
        on.on_ref("owl.wizard_id", "=", "wizard.id")
            .on("wizard.house_id", "=", 1)
    })
    .when_matched_and("owl.species", "=", "barn owl")
    .then_delete()
    .when_matched()
    .then_update_set(|set| set.set_expr("name", |eb| eb.ref_("wizard.first_name")))
    .when_not_matched()
    .then_insert_values(|set| {
        set.set("species", "snowy owl")
            .set_expr("name", |eb| eb.ref_("wizard.first_name"))
            .set_expr("wizard_id", |eb| eb.ref_("wizard.id"))
    })
    .returning("owl.name")
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
merge into "owl" using "wizard" on "owl"."wizard_id" = "wizard"."id" and "wizard"."house_id" = $1 when matched and "owl"."species" = $2 then delete when matched then update set "name" = "wizard"."first_name" when not matched then insert ("species", "name", "wizard_id") values ($3, "wizard"."first_name", "wizard"."id") returning "owl"."name"
[I64(1), Text("barn owl"), Text("snowy owl")]
```

`returning_expr` takes aliased expressions, as `select_expr` does, and the insert, update, and delete builders have it too:

```rust
let query = db
    .merge_into("owl")
    .using("wizard", "owl.wizard_id", "wizard.id")
    .when_not_matched_by_source()
    .then_delete()
    .returning_expr(|eb| [eb.fn_().call("merge_action", ()).as_("action")])
    .returning("owl.name")
    .compile()?;
println!("{}", query.sql);
```

```text
merge into "owl" using "wizard" on "owl"."wizard_id" = "wizard"."id" when not matched by source then delete returning merge_action() as "action", "owl"."name"
```

The builder has no `then_update` or `then_insert` that take an update or insert builder, no `modifyEnd`, and none of the SQL Server clauses (`top`, `output`).

## JSON columns

`eb.ref_json(column, op)` reads into a JSON column, and `key` and `at` add the steps. `JsonOp` picks the operator:

| `JsonOp` | Writes | Runs on |
| --- | --- | --- |
| `Arrow` | `"profile"->'auth'->'roles'` | Postgres, SQLite |
| `ArrowText` | `"profile"->'auth'->>'roles'` (the last step returns text) | Postgres, SQLite |
| `ArrowPath` | `"profile"->'$."auth"."roles"'` | SQLite |
| `ArrowTextPath` | `"profile"->>'$."auth"."roles"'` | SQLite |

The path forms are SQLite syntax, so a Postgres query that uses one fails in `compile()` with `UnsupportedClause`. `at` takes an array position, `at_from_end(1)` is SQLite's `[#-1]` (the last element), and `as_` names the result for `select_expr`. The builder also stands as the left side of a comparison in `and_where_expr`. A member name is written as an escaped string literal, never as raw SQL:

```rust
use kiseri::{JsonOp, Kiseri};
use kiseri_sqlite::SqliteDialect;

let db = Kiseri::new(SqliteDialect::compile_only());

let query = db
    .select_from("wizard_metadata")
    .select_expr(|eb| {
        [
            eb.ref_json("profile", JsonOp::ArrowText).key("auth").key("roles").as_("roles"),
            eb.ref_json("profile", JsonOp::ArrowTextPath).key("tags").at(0).as_("main_tag"),
            eb.ref_json("nicknames", JsonOp::ArrowTextPath).at_from_end(1).as_("last_nickname"),
        ]
    })
    .and_where_expr(|eb| eb.cmp(eb.ref_json("profile", JsonOp::ArrowText).key("house"), "=", "Gryffindor"))
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
select "profile"->'auth'->>'roles' as "roles", "profile"->>'$."tags"[0]' as "main_tag", "nicknames"->>'$[#-1]' as "last_nickname" from "wizard_metadata" where "profile"->>'house' = ?
[Text("Gryffindor")]
```

On Postgres a text step is an `E'..'` string, as every text written into Postgres SQL is: `"profile"->E'auth'->>E'roles'`. A traversal cannot go straight into `order_by`; give it an alias in `select_expr` and order by the alias.

### Nested rows

`kiseri_postgres::helpers` and `kiseri_sqlite::helpers` turn a subquery into one JSON value, so a parent row carries its children. `json_array_from` gives an array (`[]` when there are no rows), `json_object_from` gives the first row as an object, and `json_build_object` builds an object from keys and expressions. On Postgres the value is `json`, which reads as a `serde_json::Value` with the `json` feature; on SQLite it is text, which the [`ParseJsonResults` plugin](/guide/plugins#parsejsonresults) parses for you. The SQLite helpers rebuild the key list from the subquery's selections, so they take named columns only: `select_all` and `table.*` are an `InvalidReference` error, returned by `json_array_from` and `json_object_from` themselves:

```rust
use kiseri::Kiseri;
use kiseri_sqlite::SqliteDialect;
use kiseri_sqlite::helpers::json_array_from;

let db = Kiseri::new(SqliteDialect::compile_only());

let wizards = json_array_from(
    db.select_from("wizard")
        .select(["id", "first_name"])
        .and_where_ref("wizard.house_id", "=", "house.id"),
)?;
let query = db
    .select_from("house")
    .select("name")
    .select_expr(|_| [wizards.as_("wizards")])
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
select "name", (select coalesce(json_group_array(json_object(?, "agg"."id", ?, "agg"."first_name")), '[]') from (select "id", "first_name" from "wizard" where "wizard"."house_id" = "house"."id") as agg) as "wizards" from "house"
[Text("id"), Text("first_name")]
```

The Postgres helpers are the same calls without the `?`: `json_array_from(query)` writes `(select coalesce(json_agg(agg), '[]') from (query) as agg)`. The keys are bound as parameters, not written into the SQL.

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
