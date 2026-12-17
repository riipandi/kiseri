---
title: Index
description: "Buat dan hapus index dengan create_index dan drop_index: index unique, partial, dan expression."
---

# Index

Snippet memakai `db` dari [ikhtisar](/guide/schema), database SQLite in-memory, dan berjalan di dalam `async fn` yang mengembalikan `kiseri::Result<()>`.

```rust
db.schema()
    .create_table("wizard")
    .add_column_with("id", "integer", |column| column.primary_key())
    .add_column("first_name", "text")
    .add_column("last_name", "text")
    .add_column("wand", "text")
    .execute()
    .await?;

db.schema()
    .create_index("wizard_last_name_idx")
    .on("wizard")
    .columns(["last_name", "first_name"])
    .execute()
    .await?;

db.schema()
    .drop_index("wizard_last_name_idx")
    .if_exists()
    .execute()
    .await?;
```

`create_index` juga punya `unique`, `if_not_exists`, `nulls_not_distinct`, `column_expr` untuk ekspresi, `using` untuk tipe index di Postgres, dan `and_where` untuk index partial. Kondisi pada `and_where` ditulis ke SQL, seperti nilai default. Snippet ini dikompilasi untuk Postgres dengan dialect `compile_only()` dan tidak menjalankan apa pun:

```rust
use kiseri::{Kiseri, sql};
use kiseri_postgres::PostgresDialect;

let pg = Kiseri::new(PostgresDialect::compile_only());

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
