---
title: Index
description: "Buat dan hapus index dengan create_index dan drop_index: index unique, partial, expression, dan concurrent."
---

# Index

:::warning Belum dirilis
Schema builder sudah berjalan di repositori untuk SQLite dan Postgres. Belum ada yang dirilis, dan nama serta signature bisa berubah sebelum v0.1.0. Lihat [Instalasi](/guide/installation#try-the-library).
:::

Snippet memakai `db` dari [ikhtisar](/guide/schema), database SQLite in-memory, dan berjalan di dalam `async fn` yang mengembalikan `kiseri::Result<()>`.

```rust
db.schema()
    .create_index("student_last_name_idx")
    .on("student")
    .columns(["last_name", "first_name"])
    .execute()
    .await?;

db.schema()
    .drop_index("student_last_name_idx")
    .if_exists()
    .execute()
    .await?;
```

`create_index` juga punya `unique`, `if_not_exists`, `nulls_not_distinct`, `column_expr` untuk ekspresi, `using` untuk tipe index di Postgres, dan `and_where` untuk index partial. Kondisi pada `and_where` ditulis ke SQL, seperti nilai default:

```rust
let query = pg
    .schema()
    .create_index("wizard_wand_idx")
    .if_not_exists()
    .unique()
    .on("wizard")
    .column("wand")
    .and_where("wand", "is not", sql::raw("null"))
    .compile()?;
println!("{}", query.sql);
```

```text
create unique index if not exists "wizard_wand_idx" on "wizard" ("wand") where "wand" is not null
```

`drop_index` menerima `if_exists` dan `cascade`. Postgres membuat index tanpa memblokir write dengan `create index concurrently`, yang tidak ditulis oleh builder. Jalankan statement itu dari [migration yang keluar dari transaksinya](/guide/migrations/sql#statements-that-cannot-run-in-a-transaction).
