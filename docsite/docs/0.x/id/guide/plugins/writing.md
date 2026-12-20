---
title: Menulis plugin
description: Tulis plugin sendiri dengan mengimplementasikan Plugin, menulis ulang query tree dengan OperationNodeTransformer, dan membaca tree dengan OperationNodeVisitor.
---

# Menulis plugin

Implementasikan `Plugin`. Tree-nya publik, dan `OperationNodeTransformer` membangun ulang satu: defaultnya mengunjungi setiap node, jadi implementasi hanya meng-override jenis yang dipedulikannya. Plugin ini menulis setiap nama tabel dengan prefix:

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

## Aturan untuk plugin

Plugin dipakai bersama oleh setiap query dari instance dan clone-nya, dari thread mana pun, jadi ia tidak menyimpan state sendiri yang diubah query: plugin bawaan membangun transformer baru untuk setiap query. Plugin harus mengembalikan jenis root node yang sama dengan yang diterimanya (select tetap select). Kysely melempar error ketika plugin melanggar ini; Kiseri tidak memeriksa, dan jumlah row dari sebuah write mengikuti jenis node yang dikembalikan plugin.

## Membaca tree

Visitor membaca tree alih-alih menulis ulangnya. Yang ini mendaftar tabel yang disebut sebuah tree:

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

Memanggil `visit_root(&compiled.query)` pada `Tables::default()` meninggalkan `["wizard"]` di `.0`.

## Langkah berikutnya

- [Plugin bawaan](/guide/plugins/built-in) adalah plugin yang berjalan, untuk dibaca di samping pluginmu.
- [Bagaimana query berjalan](/guide/how-a-query-runs) menunjukkan dua tempat plugin terhubung.
