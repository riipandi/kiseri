---
title: Plugins
description: Plugins rewrite a query's tree before it compiles and its rows after it runs. Install the built-in schema, camelCase, JSON, and duplicate-join plugins, or write your own.
---

# Plugins

:::warning Unreleased
Plugins work in the repository on SQLite and Postgres. Nothing is released yet, and names and signatures can change before v0.1.0. See [Installation](/guide/installation#try-the-library).
:::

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

## Built-in plugins

| Plugin | What it does | Kysely's version |
| --- | --- | --- |
| `WithSchema` | Puts a schema in front of every table | `WithSchemaPlugin` |
| `CamelCase` | Snake-cases every identifier in the query, and camel-cases the columns of the rows | `CamelCasePlugin` |
| `ParseJsonResults` | Turns JSON text in the rows into `Value::Json` (feature `json`) | `ParseJSONResultsPlugin` |
| `DeduplicateJoins` | Drops a join that the query already has | `DeduplicateJoinsPlugin` |

Kysely needs a plugin, `HandleEmptyInListsPlugin`, for two fixes that Kiseri's compiler already makes: it writes `in ()` as `1 = 0`, and a comparison with `None` as `is null`. There is no such plugin here.

### WithSchema

`WithSchema::new(schema)` writes the schema in front of each table a query names: the tables of `from`, joins, `into`, `update`, and `using`, the table part of a column reference, and the table a foreign key points at. An alias is not touched, a table that already has a schema keeps it, and a name that a `with` clause defines is not a table, so it stays as written. A subquery qualifies its own tables.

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

### CamelCase

`CamelCase::new()` snake-cases every identifier of a query: a table, a column, an alias, a CTE name. Raw SQL, function names, JSON path members, and values are left alone. It camel-cases every column name of a result. With the `json` feature it also camel-cases the keys of a JSON object in a result, and the objects in an array, unless you turn that off.

| Method | Effect |
| --- | --- |
| `upper_case(true)` | Writes `FIRST_NAME`, and reads upper-case columns back |
| `underscore_before_digits(true)` | `address1` becomes `address_1` |
| `underscore_between_uppercase_letters(true)` | `userID` becomes `user_i_d`, not `user_id` |
| `maintain_nested_object_keys(true)` | Leaves the keys inside a JSON value as the database wrote them |

### ParseJsonResults

SQLite has no JSON type, so `json_object` and `json_group_array` return text. `ParseJsonResults::new()` parses each text value that starts with `{` and ends with `}`, or starts with `[` and ends with `]`, into a `Value::Json`. A text that does not parse stays text. It also parses a string inside a parsed value that looks like JSON. Install it before `CamelCase`, so the keys are an object by the time `CamelCase` reads them:

```rust
use kiseri::Value;
use kiseri::plugin::{CamelCase, ParseJsonResults};
use kiseri_sqlite::helpers::json_array_from;

// `plain` is a `Kiseri` over the `house` and `wizard` tables of "Running queries".
let db = plain
    .with_plugin(ParseJsonResults::new())
    .with_plugin(CamelCase::new());

let wizards = json_array_from(
    db.select_from("wizard")
        .select(["first_name", "last_name"])
        .and_where_ref("wizard.house_id", "=", "house.id")
        .order_by("wizard.id"),
)?;
let house = db
    .select_from("house")
    .select("name")
    .select_expr(|_| [wizards.as_("wizardList")])
    .execute_take_first_or_throw()
    .await?;

if let Value::Json(json) = house.get::<Value>("wizardList")? {
    println!("{json}");
}
```

```text
[{"firstName":"Harry","lastName":"Potter"},{"firstName":"Hermione","lastName":"Granger"}]
```

### DeduplicateJoins

`DeduplicateJoins::new()` removes a join that is equal to an earlier join of the same select, update, or delete: the same type, table, alias, and condition, with the same bound values. The first one stays, so the order of the joins is kept. It lets code add the joins it needs one helper at a time:

```rust
use kiseri::plugin::DeduplicateJoins;

let dedup = db.with_plugin(DeduplicateJoins::new());
let query = dedup
    .select_from("wizard")
    .inner_join("house", "house.id", "wizard.house_id")
    .inner_join("house", "house.id", "wizard.house_id")
    .select_all()
    .compile()?;
println!("{}", query.sql);
```

```text
select * from "wizard" inner join "house" on "house"."id" = "wizard"."house_id"
```

## Write a plugin

Implement `Plugin`. The tree is public, and `OperationNodeTransformer` rebuilds one: its defaults visit every node, so an implementation overrides only the kinds it cares about. This plugin writes every table name with a prefix:

```rust
use kiseri::operation_node::{
    IdentifierNode, OperationNodeTransformer, RootNode, SchemableIdentifierNode, TableNode,
};
use kiseri::plugin::Plugin;
use kiseri::{Kiseri, QueryId, Result};
use kiseri_sqlite::SqliteDialect;

struct PrefixTables(&'static str);

impl OperationNodeTransformer for PrefixTables {
    fn transform_table(&mut self, node: TableNode) -> TableNode {
        TableNode {
            table: SchemableIdentifierNode {
                schema: node.table.schema,
                identifier: IdentifierNode {
                    name: format!("{}{}", self.0, node.table.identifier.name),
                },
            },
        }
    }
}

struct Prefix(&'static str);

impl Plugin for Prefix {
    fn transform_query(&self, _query_id: QueryId, node: RootNode) -> RootNode {
        PrefixTables(self.0).transform_root(node)
    }
}

fn main() -> Result<()> {
    let db = Kiseri::new(SqliteDialect::compile_only()).with_plugin(Prefix("hogwarts_"));
    let query = db
        .select_from("wizard")
        .select(["first_name"])
        .and_where("house_id", "=", 1)
        .compile()?;
    println!("{}", query.sql);
    Ok(())
}
```

```text
select "first_name" from "hogwarts_wizard" where "house_id" = ?
```

A plugin is shared by every query of the instance and its clones, from any thread, so it holds no state of its own that a query changes: the built-in plugins build a new transformer for each query. A plugin must return the same kind of root node it was given (a select stays a select). Kysely throws when a plugin breaks this; Kiseri does not check, and the row counts of a write follow the kind of the node the plugin returns.

A visitor reads a tree instead of rewriting it. This one lists the tables a tree names:

```rust
use kiseri::operation_node::{OperationNodeVisitor, TableNode};

#[derive(Default)]
struct Tables(Vec<String>);

impl OperationNodeVisitor for Tables {
    fn visit_table(&mut self, node: &TableNode) {
        self.0.push(node.table.identifier.name.clone());
    }
}
```

Calling `visit_root(&compiled.query)` on `Tables::default()` leaves `["wizard"]` in `.0`.

## What plugins do not touch

- **Introspection.** `db.introspection()` reads the catalog with no plugin, as Kysely does, so `CamelCase` cannot rename a catalog column.
- **The migrator's own table.** The statements the [Migrator](/guide/migrations) runs on its table skip plugins, so a schema or a case conversion cannot move or rename it. The queries inside a Rust migration use the plugins of the instance.
- **Raw SQL.** Text you wrote with `sql::raw` is not rewritten.

## Where to go next

- [How a query runs](/guide/how-a-query-runs) shows the two places plugins hook in.
- [Query builder](/guide/query-builder) has the builders the plugins rewrite, and [Limitations](/guide/limitations) says what is missing.
