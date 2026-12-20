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

`drop_index` menerima `if_exists` dan `cascade`. MySQL membutuhkan tabelnya: `drop_index("wizard_last_name_idx").on("wizard")`. Postgres membuat index tanpa memblokir write dengan `create index concurrently`, yang tidak ditulis oleh builder. Jalankan statement itu dari [migration yang keluar dari transaksinya](/guide/migrations/sql#statements-that-cannot-run-in-a-transaction).

## Index MySQL {#mysql-indexes}

MySQL menulis method index sebelum tabel, jadi `using("hash")` menghasilkan `create index .. using hash on ..`. MySQL tidak punya index parsial, tidak punya `if not exists` pada `create_index`, dan tidak punya `if exists` pada `drop_index`: compiler mengembalikan `UnsupportedClause` untuk masing-masing, dan server menolak `nulls_not_distinct`. MariaDB menjalankan `if not exists` dan `if exists` pada index, dan tidak punya functional index. MySQL juga menambah index di dalam `alter_table`, dengan `add_index`, yang menerima `unique`, `column`, `columns`, `column_expr`, dan `using`. Snippet ini dikompilasi untuk MySQL dengan dialect `compile_only()` dan tidak menjalankan apa pun:

```rust
use kiseri::Kiseri;
use kiseri_mysql::MysqlDialect;

let my = Kiseri::new(MysqlDialect::compile_only());

let create = my
    .schema()
    .create_index("wizard_name_idx")
    .on("wizard")
    .using("hash")
    .unique()
    .columns(["first_name", "last_name"])
    .compile()?;
println!("{}", create.sql);

let add = my
    .schema()
    .alter_table("wizard")
    .add_index("wizard_house_idx")
    .column("house_id")
    .compile()?;
println!("{}", add.sql);
```

```text
create unique index `wizard_name_idx` using hash on `wizard` (`first_name`, `last_name`)
alter table `wizard` add index `wizard_house_idx` (`house_id`)
```

SQLite dan Postgres menolak `add_index` dengan `UnsupportedClause`: keduanya memakai `create_index`.
