---
title: Plugin
description: Plugin menulis ulang tree sebuah query sebelum dikompilasi dan row-nya setelah dijalankan. Pasang plugin bawaan untuk schema, camelCase, JSON, dan duplicate join, atau tulis sendiri.
---

# Plugin

:::warning Belum dirilis
Plugin sudah jalan di repositori, di SQLite dan Postgres. Belum ada yang dirilis, dan nama serta signature bisa berubah sebelum v0.1.0. Lihat [Instalasi](/guide/installation#try-the-library).
:::

Plugin mengubah query tanpa mengubah kode yang menyusunnya. Ia punya dua hook, sama seperti `KyselyPlugin` milik Kysely:

1. **Sebelum compile.** `transform_query` menerima [node tree](/guide/how-a-query-runs#1-build-the-tree) query by value dan mengembalikan tree baru. Plugin yang menambahkan schema ke setiap tabel, atau mengubah `firstName` menjadi `first_name`, melakukannya di sini.
2. **Setelah execute.** `transform_result` menerima `QueryResult` dan mengembalikan yang sudah diubah. Plugin yang mengubah nama kolom kembali ke camelCase, atau mem-parse teks JSON, melakukannya di sini.

Kedua hook punya default yang mengembalikan apa yang diterimanya, jadi plugin cukup menulis bagian yang dibutuhkan. Keduanya sinkron.

## Memasang plugin

`with_plugin` mengembalikan `Kiseri` baru yang juga menjalankan plugin itu. Instance yang kamu panggil tidak berubah, jadi kamu bisa menyimpan yang polos di sampingnya:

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

- `with_schema("hogwarts")` sama dengan `with_plugin(WithSchema::new("hogwarts"))` yang diletakkan paling depan.
- `without_plugins()` mengembalikan instance tanpa plugin.
- [Transaksi, blok `connection`](/guide/transactions), dan setiap builder yang dimulai dari keduanya mempertahankan plugin dari instance yang memulainya.

Plugin berjalan sesuai urutan pemasangan, untuk kedua hook. Hook hasil tidak dijalankan dalam urutan terbalik. `compile()` menampilkan SQL setelah plugin berjalan, dan `CompiledQuery::query` adalah tree yang sudah ditulis ulang. Subquery yang kamu bangun dari instance yang sama ditulis ulang sekali, sebagai bagian dari query tempat ia berada. Query yang di-stream menjalankan `transform_result` sekali untuk setiap chunk.

Kedua hook melihat `QueryId` yang sama untuk satu query, yang juga id dari `CompiledQuery` dan event [logging](/guide/operations/logging). `QueryId` mengimplementasikan `Display`.

## Plugin bawaan

| Plugin | Fungsinya | Versi Kysely |
| --- | --- | --- |
| `WithSchema` | Menaruh schema di depan setiap tabel | `WithSchemaPlugin` |
| `CamelCase` | Mengubah setiap identifier di query menjadi snake case, dan kolom row menjadi camel case | `CamelCasePlugin` |
| `ParseJsonResults` | Mengubah teks JSON di row menjadi `Value::Json` (feature `json`) | `ParseJSONResultsPlugin` |
| `DeduplicateJoins` | Membuang join yang sudah ada di query | `DeduplicateJoinsPlugin` |

Kysely membutuhkan plugin, `HandleEmptyInListsPlugin`, untuk dua perbaikan yang sudah dilakukan compiler Kiseri: ia menulis `in ()` sebagai `1 = 0`, dan perbandingan dengan `None` sebagai `is null`. Plugin seperti itu tidak ada di sini.

### WithSchema

`WithSchema::new(schema)` menulis schema di depan setiap tabel yang disebut query: tabel di `from`, join, `into`, `update`, dan `using`, bagian tabel dari referensi kolom, dan tabel yang ditunjuk foreign key. Alias tidak disentuh, tabel yang sudah punya schema mempertahankannya, dan nama yang didefinisikan clause `with` bukan tabel, jadi tetap seperti yang ditulis. Subquery mengualifikasi tabelnya sendiri.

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

Schema dikutip sebagai identifier. SQLite tidak punya schema, jadi di sana namanya harus berupa database yang di-attach (`attach database 'archive.db' as archive`). `json_agg(wizard)` dan `to_json(wizard)` menerima argumen tabel yang merupakan row, bukan nama, dan dibiarkan seperti yang ditulis.

### CamelCase

`CamelCase::new()` mengubah setiap identifier query menjadi snake case: tabel, kolom, alias, nama CTE. Raw SQL, nama function, anggota JSON path, dan nilai dibiarkan. Ia mengubah setiap nama kolom hasil menjadi camel case. Dengan feature `json`, ia juga mengubah key objek JSON di hasil, dan objek di dalam array, kecuali kamu mematikannya.

| Method | Efek |
| --- | --- |
| `upper_case(true)` | Menulis `FIRST_NAME`, dan membaca kembali kolom huruf besar |
| `underscore_before_digits(true)` | `address1` menjadi `address_1` |
| `underscore_between_uppercase_letters(true)` | `userID` menjadi `user_i_d`, bukan `user_id` |
| `maintain_nested_object_keys(true)` | Membiarkan key di dalam nilai JSON seperti yang ditulis database |

### ParseJsonResults {#parsejsonresults}

SQLite tidak punya type JSON, jadi `json_object` dan `json_group_array` mengembalikan teks. `ParseJsonResults::new()` mem-parse setiap nilai teks yang diawali `{` dan diakhiri `}`, atau diawali `[` dan diakhiri `]`, menjadi `Value::Json`. Teks yang tidak bisa di-parse tetap menjadi teks. Ia juga mem-parse string di dalam nilai hasil parse yang tampak seperti JSON. Pasang sebelum `CamelCase`, supaya key sudah berupa objek ketika `CamelCase` membacanya:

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

`DeduplicateJoins::new()` membuang join yang sama dengan join sebelumnya di select, update, atau delete yang sama: type, tabel, alias, dan kondisi yang sama, dengan nilai bind yang sama. Yang pertama dipertahankan, jadi urutan join terjaga. Ini memungkinkan kode menambahkan join yang dibutuhkannya satu helper demi satu:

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

## Menulis plugin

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

Plugin dipakai bersama oleh setiap query dari instance dan clone-nya, dari thread mana pun, jadi ia tidak menyimpan state sendiri yang diubah query: plugin bawaan membangun transformer baru untuk setiap query. Plugin harus mengembalikan jenis root node yang sama dengan yang diterimanya (select tetap select). Kysely melempar error ketika plugin melanggar ini; Kiseri tidak memeriksa, dan jumlah row dari sebuah write mengikuti jenis node yang dikembalikan plugin.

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

## Yang tidak disentuh plugin

- **Introspection.** `db.introspection()` membaca katalog tanpa plugin, seperti Kysely, jadi `CamelCase` tidak bisa mengganti nama kolom katalog.
- **Tabel milik migrator sendiri.** Statement yang dijalankan [Migrator](/guide/migrations) pada tabelnya melewati plugin, jadi schema atau konversi case tidak bisa memindahkan atau mengganti namanya. Query di dalam migration Rust memakai plugin dari instance.
- **Raw SQL.** Teks yang kamu tulis dengan `sql::raw` tidak ditulis ulang.

## Langkah berikutnya

- [Bagaimana query berjalan](/guide/how-a-query-runs) menunjukkan dua tempat plugin terhubung.
- [Query builder](/guide/query-builder) berisi builder yang ditulis ulang plugin, dan [Batasan](/guide/limitations) menjelaskan apa yang belum ada.
