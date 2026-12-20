---
title: Writing a plugin
description: Write your own plugin by implementing Plugin, rewriting the query tree with an OperationNodeTransformer, and reading a tree with an OperationNodeVisitor.
---

# Writing a plugin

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

## Rules for a plugin

A plugin is shared by every query of the instance and its clones, from any thread, so it holds no state of its own that a query changes: the built-in plugins build a new transformer for each query. A plugin must return the same kind of root node it was given (a select stays a select). Kysely throws when a plugin breaks this; Kiseri does not check, and the row counts of a write follow the kind of the node the plugin returns.

## Read a tree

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

## Where to go next

- [Built-in plugins](/guide/plugins/built-in) are working plugins to read next to your own.
- [How a query runs](/guide/how-a-query-runs) shows the two places plugins hook in.
