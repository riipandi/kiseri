---
title: Plugins
description: Plugins are planned. They will rewrite a query's tree before it compiles and its rows after it runs. Today you can use the operation-node transformer and visitor yourself.
---

# Plugins

:::warning Planned
Plugins are not built. There is no plugin trait, no way to install one, and nothing in [how a query runs](/guide/how-a-query-runs) calls one. This page says what they are for and what you can do with the node tree today. Names and signatures are not decided.
:::

A plugin changes a query without changing the code that builds it. Kysely's `KyselyPlugin` is the model: it has one hook that rewrites the query before it compiles, and one that rewrites the result after it runs. A plugin for Kiseri would work the same way:

1. **Before compile.** It takes the query's [node tree](/guide/how-a-query-runs#1-build-the-tree) by value and returns a new tree. A plugin that adds a schema to every table, or turns `first_name` into `firstName`, does it here.
2. **After execute.** It takes the rows and returns changed rows. A plugin that turns column names back into `snake_case`, or parses JSON text, does it here.

Plugins would run in the order they were installed, and both hooks would see the same query id. Where a plugin is installed, on the `Kiseri` instance or on one builder, is not decided.

## What you can do today

The tree is public. `CompiledQuery::query` holds the `RootNode` a query compiled from, and two traits walk it: `OperationNodeTransformer` rebuilds a tree, and `OperationNodeVisitor` reads one. Their defaults visit every node, so an implementation overrides only the kinds it cares about.

This transformer writes every table name with a prefix. It compiles the same query before and after, on SQLite:

```rust
use kiseri::dialect::Dialect;
use kiseri::operation_node::{
    IdentifierNode, OperationNodeTransformer, SchemableIdentifierNode, TableNode,
};
use kiseri::{Kiseri, Result};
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

fn main() -> Result<()> {
    let db = Kiseri::new(SqliteDialect::compile_only());
    let compiled = db
        .select_from("wizard")
        .select(["first_name"])
        .and_where("house_id", "=", 1)
        .compile()?;
    println!("{}", compiled.sql);

    let tree = PrefixTables("hogwarts_").transform_root(compiled.query);
    let rewritten = SqliteDialect::compile_only()
        .create_query_compiler()
        .compile_query(&tree, compiled.query_id)?;
    println!("{}", rewritten.sql);
    Ok(())
}
```

```text
select "first_name" from "wizard" where "house_id" = ?
select "first_name" from "hogwarts_wizard" where "house_id" = ?
```

A visitor collects instead of rewriting. This one lists the tables a tree names:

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

This is a tool for your own code, not a plugin. A tree you rewrite this way is compiled by you, and `execute` still sends the query as built, so nothing yet changes what a builder runs.

## Ideas for built-in plugins

These are ideas, not promises. Each has a Kysely plugin that does the same.

| Idea | What it would do | Kysely's version |
| --- | --- | --- |
| Case conversion | Map `snake_case` names to another case in the query, and back in the rows | `CamelCasePlugin` |
| Default schema | Put every table in a named schema | `WithSchemaPlugin` |
| JSON results | Parse JSON text columns in the rows | `ParseJSONResultsPlugin` |
| Duplicate joins | Drop a join that the query already has | `DeduplicateJoinsPlugin` |

Kysely needs a plugin for two fixes that Kiseri's compiler already makes: it writes `in ()` as `1 = 0`, and a comparison with `None` as `is null`.

## Where to go next

- [How a query runs](/guide/how-a-query-runs) shows the two places a plugin would hook in.
- [Roadmap](/guide/roadmap) lists plugins in the wider query surface, and [Limitations](/guide/limitations) says what is missing.
