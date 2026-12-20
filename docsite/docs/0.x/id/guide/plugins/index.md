---
title: Plugin
description: Plugin menulis ulang tree sebuah query sebelum dikompilasi dan row-nya setelah dijalankan. Pasang plugin bawaan untuk schema, camelCase, JSON, dan duplicate join, atau tulis sendiri.
---

# Plugin

Plugin mengubah query tanpa mengubah kode yang menyusunnya. Ia punya dua hook, sama seperti `KyselyPlugin` milik Kysely:

1. **Sebelum compile.** `transform_query` menerima [node tree](/guide/how-a-query-runs#1-build-the-tree) query by value dan mengembalikan tree baru. Plugin yang menambahkan schema ke setiap tabel, atau mengubah `firstName` menjadi `first_name`, melakukannya di sini.
2. **Setelah execute.** `transform_result` menerima `QueryResult` dan mengembalikan yang sudah diubah. Plugin yang mengubah nama kolom kembali ke camelCase, atau mem-parse teks JSON, melakukannya di sini.

Kedua hook punya default yang mengembalikan apa yang diterimanya, jadi plugin cukup menulis bagian yang dibutuhkan. Keduanya sinkron.

## Memasang plugin {#install-a-plugin}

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

## Yang tidak disentuh plugin

- **Introspection.** `db.introspection()` membaca katalog tanpa plugin, seperti Kysely, jadi `CamelCase` tidak bisa mengganti nama kolom katalog.
- **Tabel milik migrator sendiri.** Statement yang dijalankan [Migrator](/guide/migrations) pada tabelnya melewati plugin, jadi schema atau konversi case tidak bisa memindahkan atau mengganti namanya. Query di dalam migration Rust memakai plugin dari instance.
- **Raw SQL.** Teks yang kamu tulis dengan `sql::raw` tidak ditulis ulang.

## Di bagian ini

| Halaman | Baca ini kalau |
| --- | --- |
| [Plugin bawaan](/guide/plugins/built-in) | Kamu ingin mengualifikasi tabel dengan schema, mengubah case, mem-parse JSON, atau membuang join ganda |
| [Menulis plugin](/guide/plugins/writing) | Kamu butuh penulisan ulang yang tidak dilakukan plugin bawaan |

## Langkah berikutnya

- [Bagaimana query berjalan](/guide/how-a-query-runs) menunjukkan dua tempat plugin terhubung.
- [Query builder](/guide/query-builder) berisi builder yang ditulis ulang plugin, dan [Batasan](/guide/limitations) menjelaskan apa yang belum ada.
