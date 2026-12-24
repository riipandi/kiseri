---
title: Insert, update, delete, and merge
description: Write rows with insert, update, and delete, resolve conflicts with on_conflict, merge on Postgres, and use the MySQL write methods, with the SQL each one compiles to.
---

# Insert, update, delete, and merge

The write statements of the [query builder](/guide/query-builder): `insert_into`, `update_table`, `delete_from`, `on_conflict`, and `merge_into`, and the write methods that only MySQL runs. SQL Server has no `returning` and no `on conflict` either: it writes `returning` as `output` and refuses the upsert forms (see [SQL Server](/guide/drivers/official/mssql#output)). ClickHouse has neither, and writes an update as `alter table .. update` (see [ClickHouse](/guide/drivers/official/clickhouse#mutations)). Each snippet uses `compile_only()`, so it shows the SQL without a database.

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

Select queries also take `select_all`, `distinct`, `group_by`, `having`, `limit`, and `offset`, and the [joins](/guide/query-builder/joins).

To insert the rows of a query, name the columns and give `expression` a select. It replaces `values`, and `values` replaces it. Selecting a value that is not a column goes through `select_expr` with `eb.val(..)`; a [common table expression](/guide/query-builder/select#common-table-expressions) can feed it too:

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

SQLite also has its own insert actions. `or_abort`, `or_fail`, `or_ignore`, `or_replace`, and `or_rollback` on an insert write `insert or ignore into ...`, and `replace_into` on `db` writes `replace into`. Postgres refuses them with `UnsupportedClause`. DuckDB runs `or_ignore` and `or_replace` and refuses `or_abort`, `or_fail`, and `or_rollback`, and it refuses `replace_into` too:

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

## MySQL writes {#mysql-writes}

MySQL has no `returning` and no `on conflict`, and it has write methods of its own. `ignore` on an insert writes `insert ignore into`, which skips a row that breaks a unique key. It is separate from `or_ignore`, which is the SQLite form and which MySQL refuses. `on_duplicate_key_update(column, value)` updates the row that exists in place of the insert, and `on_duplicate_key_update_expr(column, |eb| ..)` takes an expression. Each call adds one assignment, as `set` does on an update. `order_by` and `limit` on an update or a delete pick which rows change, and `limit` is bound as a parameter. This snippet compiles for MySQL with a `compile_only()` dialect and runs nothing:

```rust
use kiseri::Kiseri;
use kiseri_mysql::MysqlDialect;

let db = Kiseri::new(MysqlDialect::compile_only());

let ignore = db
    .insert_into("house")
    .ignore()
    .values([("name", "Hufflepuff".into()), ("founder", "Helga Hufflepuff".into())])
    .compile()?;

let upsert = db
    .insert_into("house")
    .values([("name", "Gryffindor".into()), ("founder", "Godric Gryffindor".into())])
    .on_duplicate_key_update("founder", "Godric Gryffindor")
    .on_duplicate_key_update_expr("updated_at", |eb| eb.fn_().call("now", ()))
    .compile()?;

let update = db
    .update_table("wizard")
    .set("house_id", 1)
    .and_where("last_name", "=", "Weasley")
    .order_by("first_name")
    .limit(2)
    .compile()?;

let delete = db.delete_from("owl").order_by("id").limit(1).compile()?;

for query in [ignore, upsert, update, delete] {
    println!("{}", query.sql);
    println!("{:?}", query.parameters);
}
```

```text
insert ignore into `house` (`name`, `founder`) values (?, ?)
[Text("Hufflepuff"), Text("Helga Hufflepuff")]
insert into `house` (`name`, `founder`) values (?, ?) on duplicate key update `founder` = ?, `updated_at` = now()
[Text("Gryffindor"), Text("Godric Gryffindor"), Text("Godric Gryffindor")]
update `wizard` set `house_id` = ? where `last_name` = ? order by `first_name` limit ?
[I64(1), Text("Weasley"), I64(2)]
delete from `owl` order by `id` limit ?
[I64(1)]
```

SQLite, Postgres, and DuckDB refuse `ignore`, `on_duplicate_key_update`, and `order_by` and `limit` on an update or a delete with `UnsupportedClause`: SQLite's bundled library rejects them too, and Postgres uses `on_conflict` instead. `returning` is refused on MySQL for the same reason, so read `insert_id` of the result, which is the first id of a multi-row insert. MariaDB runs `returning` on an insert and a delete, and refuses it on an update. See the [MySQL driver](/guide/drivers/official/mysql#limits) for the full list of what MySQL refuses, and the [MariaDB driver](/guide/drivers/official/mariadb#runs) for what MariaDB runs instead.

### Several tables in one statement {#multi-table}

`update_table` and `delete_from` take an array or a `Vec` of tables when you give them more than one. An update then names all of them before `set`, and the `where` ties them together. A delete names the tables to delete from after `from`, and `using` names the tables the rows come from, joined as usual. Both are MySQL and MariaDB forms. The list holds table names with an optional alias, not subqueries:

```rust
use kiseri::Kiseri;
use kiseri_mysql::MysqlDialect;

let db = Kiseri::new(MysqlDialect::compile_only());

let update = db
    .update_table(["wizard", "house"])
    .set("wizard.year", 7)
    .set("house.founder", "Godric Gryffindor")
    .and_where_ref("wizard.house_id", "=", "house.id")
    .and_where("house.name", "=", "Gryffindor")
    .compile()?;

let delete = db
    .delete_from(["wizard", "house"])
    .using("wizard")
    .inner_join("house", "house.id", "wizard.house_id")
    .and_where("house.name", "=", "Slytherin")
    .compile()?;

for query in [update, delete] {
    println!("{}", query.sql);
    println!("{:?}", query.parameters);
}
```

```text
update `wizard`, `house` set `wizard`.`year` = ?, `house`.`founder` = ? where `wizard`.`house_id` = `house`.`id` and `house`.`name` = ?
[I64(7), Text("Godric Gryffindor"), Text("Gryffindor")]
delete from `wizard`, `house` using `wizard` inner join `house` on `house`.`id` = `wizard`.`house_id` where `house`.`name` = ?
[Text("Slytherin")]
```

Postgres, SQLite, and DuckDB refuse both with `UnsupportedClause`. MySQL itself rejects `order_by`, `limit`, and `returning` on these forms, and the error comes from the server.

## Merge into

`merge_into(table)` compares a target table with a source and acts on each row by how it matched. `using` names the source and the `on` condition (`using_on` takes a closure for more than one condition). Each `when_matched`, `when_not_matched`, or `when_not_matched_by_source` starts a branch, and the `then_*` method that follows ends it, so a branch always has an action. A branch with no action does not exist in the types, and a merge with no branch at all is an `InvalidMerge` error from `compile()`.

`then_delete` and `then_do_nothing` take no argument. `then_update_set` and `then_insert_values` take a closure that adds `set(column, value)` or `set_expr(column, |eb| ..)`. A column here is a plain name, because Postgres refuses `"owl"."name"` on the left of `set`. Each `when_*` method has `_and`, `_and_ref`, and `_and_expr` forms that add a condition, as `and_where` does. `returning` and `returning_expr` read the rows the merge changed, and `execute_result` returns a `MergeResult` with `num_changed_rows`.

Postgres and SQL Server have `merge`, so the SQLite compiler returns `UnsupportedClause`. SQL Server ends the statement with the `;` T-SQL requires and writes `returning` as `output inserted.<column>`, so a row the merge deleted reads as NULLs. Kiseri supports Postgres 17 and newer, and every `merge_into` feature works on all of them. A server below 17 is unsupported: the builder writes the same SQL, and the older server refuses what it does not know (`when_not_matched_by_source`, `returning`, `merge_action()`) when the query runs:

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

The builder has no `then_update` or `then_insert` that take an update or insert builder, no `modifyEnd`, and none of the SQL Server clauses (`top`, `output .. into`): `returning` writes `output` for you.
