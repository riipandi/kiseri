---
title: Expressions, functions, and JSON
description: Cast, between, and parentheses, functions, aggregates, window functions, case, and JSON columns in the expression builder.
---

# Expressions, functions, and JSON

The expression builder of the [query builder](/guide/query-builder): casts and ranges, functions and `case`, and JSON columns. Each snippet uses `compile_only()`, so it shows the SQL without a database.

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

`call(name, args)` is any other function, and `agg(name, args)` is any other aggregate, such as `string_agg` with `distinct` and an `order by` inside the parentheses. A function name is written into the SQL as it is, so it must be `name` or `schema.name`. Each part starts with an ASCII letter or an underscore and holds only ASCII letters, digits, and underscores. Any other name is an error that `compile()` returns, and a name that needs quoting goes through `sql::raw`:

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

## JSON columns

`eb.ref_json(column, op)` reads into a JSON column, and `key` and `at` add the steps. `JsonOp` picks the operator:

| `JsonOp` | Writes | Runs on |
| --- | --- | --- |
| `Arrow` | `"profile"->'auth'->'roles'` | Postgres, SQLite |
| `ArrowText` | `"profile"->'auth'->>'roles'` (the last step returns text) | Postgres, SQLite |
| `ArrowPath` | `"profile"->'$."auth"."roles"'` | SQLite |
| `ArrowTextPath` | `"profile"->>'$."auth"."roles"'` | SQLite |

The path forms are SQLite syntax, so a Postgres query that uses one fails in `compile()` with `UnsupportedClause`. `at` takes an array position, `at_from_end(1)` is SQLite's `[#-1]` (the last element), and `as_` names the result for `select_expr`. A hand-built array location that is not an integer or `#-` plus digits fails `compile()` with `Error::InvalidJsonArrayLocation`. The builder also stands as the left side of a comparison in `and_where_expr`. A member name is written as an escaped string literal, never as raw SQL:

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

On Postgres a text step is an `E'..'` string, as every text written into Postgres SQL is: `"profile"->E'auth'->>E'roles'`. DuckDB writes the whole reference in parentheses, `("profile"->'auth'->'roles') = $1`, because its `->` binds more loosely than `=`: see [DuckDB](/guide/drivers/official/duckdb#limits). A traversal cannot go straight into `order_by`; give it an alias in `select_expr` and order by the alias.

### Nested rows

`kiseri_postgres::helpers` and `kiseri_sqlite::helpers` turn a subquery into one JSON value, so a parent row carries its children. `json_array_from` gives an array (`[]` when there are no rows), `json_object_from` gives the first row as an object, and `json_build_object` builds an object from keys and expressions. On Postgres the value is `json`, which reads as a `serde_json::Value` with the `json` feature; on SQLite it is text, which the [`ParseJsonResults` plugin](/guide/plugins/built-in/parse-json-results) parses for you. The SQLite helpers rebuild the key list from the subquery's selections, so they take named columns only: `select_all` and `table.*` are an `InvalidReference` error, returned by `json_array_from` and `json_object_from` themselves:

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
