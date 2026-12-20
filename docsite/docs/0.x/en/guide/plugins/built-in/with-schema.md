---
title: WithSchema
description: WithSchema writes a schema in front of every table a query names.
---

# WithSchema

`WithSchema::new(schema)` writes the schema in front of each table a query names: the tables of `from`, joins, `into`, `update`, and `using`, the table part of a column reference, and the table a foreign key points at. An alias is not touched, a table that already has a schema keeps it, and a name that a `with` clause defines is not a table, so it stays as written. A subquery qualifies its own tables.

The examples use `db`, the `Kiseri` built in [Install a plugin](/guide/plugins#install-a-plugin).

```rust
let hogwarts = db.with_schema("hogwarts");

let query = hogwarts
    .select_from("wizard as w")
    .inner_join("house", "house.id", "w.house_id")
    .select(["w.first_name", "house.name"])
    .compile()?;
println!("{}", query.sql);
```

```text
select "w"."first_name", "hogwarts"."house"."name" from "hogwarts"."wizard" as "w" inner join "hogwarts"."house" on "hogwarts"."house"."id" = "w"."house_id"
```

The schema is quoted as an identifier. SQLite has no schemas, so there the name has to be an attached database (`attach database 'archive.db' as archive`). `json_agg(wizard)` and `to_json(wizard)` take a table argument that is the row, not the name, and it is left as written.

## Where to go next

- [Built-in plugins](/guide/plugins/built-in) lists the four,, and the Kysely plugin each one mirrors.
- [Writing a plugin](/guide/plugins/writing) shows how to make one of your own.
