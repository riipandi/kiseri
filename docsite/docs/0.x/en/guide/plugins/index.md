---
title: Plugins
description: Plugins rewrite a query's tree before it compiles and its rows after it runs. Install the built-in schema, camelCase, JSON, and duplicate-join plugins, or write your own.
---

# Plugins

A plugin changes a query without changing the code that builds it. It has two hooks, the same two Kysely's `KyselyPlugin` has:

1. **Before compile.** `transform_query` takes the query's [node tree](/guide/how-a-query-runs#1-build-the-tree) by value and returns a new tree. A plugin that adds a schema to every table, or turns `firstName` into `first_name`, does it here.
2. **After execute.** `transform_result` takes the `QueryResult` and returns a changed one. A plugin that turns column names back into camelCase, or parses JSON text, does it here.

Both hooks have a default that returns what they get, so a plugin writes the half it needs. They are synchronous.

## Install a plugin

`with_plugin` returns a new `Kiseri` that also runs the plugin. The instance you called it on does not change, so you can keep a plain one beside it:

```rust
use kiseri::Kiseri;
use kiseri::plugin::CamelCase;
use kiseri_sqlite::SqliteDialect;

let db = Kiseri::new(SqliteDialect::compile_only());
let camel = db.with_plugin(CamelCase::new());

let query = camel
    .select_from("spellBook")
    .select(["spellName", "castBy as caster"])
    .and_where("spellName", "=", "Lumos")
    .compile()?;
println!("{}", query.sql);
```

```text
select "spell_name", "cast_by" as "caster" from "spell_book" where "spell_name" = ?
```

- `with_schema("hogwarts")` is `with_plugin(WithSchema::new("hogwarts"))` placed first.
- `without_plugins()` returns an instance with none.
- A [transaction, a `connection` block](/guide/transactions), and every builder started from them keep the plugins of the instance that started them.

Plugins run in the order they were installed, for both hooks. The result hook is not run in reverse. `compile()` shows the SQL after the plugins ran, and `CompiledQuery::query` is the rewritten tree. A subquery you built from the same instance is rewritten once, as part of the query it sits in. A streamed query runs `transform_result` once for each chunk.

The two hooks see the same `QueryId` for one query, which is also the id of `CompiledQuery` and of the [logging](/guide/operations/logging) event. `QueryId` implements `Display`.

## What plugins do not touch

- **Introspection.** `db.introspection()` reads the catalog with no plugin, as Kysely does, so `CamelCase` cannot rename a catalog column.
- **The migrator's own table.** The statements the [Migrator](/guide/migrations) runs on its table skip plugins, so a schema or a case conversion cannot move or rename it. The queries inside a Rust migration use the plugins of the instance.
- **Raw SQL.** Text you wrote with `sql::raw` is not rewritten.

## In this section

| Page | Read it when |
| --- | --- |
| [Built-in plugins](/guide/plugins/built-in) | You want to schema-qualify tables, convert case, parse JSON, or drop duplicate joins |
| [Writing a plugin](/guide/plugins/writing) | You need a rewrite the built-in plugins do not make |

## Where to go next

- [How a query runs](/guide/how-a-query-runs) shows the two places plugins hook in.
- [Query builder](/guide/query-builder) has the builders the plugins rewrite, and [Limitations](/guide/limitations) says what is missing.
