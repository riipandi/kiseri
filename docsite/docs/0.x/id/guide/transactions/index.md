---
title: Transaksi dan koneksi
description: "Jalankan query di satu koneksi: transaksi dalam closure, transaksi yang kamu akhiri sendiri, koneksi yang dipin, dan apa yang terjadi saat transaksi di-drop."
---

# Transaksi dan koneksi

:::warning Belum dirilis
Transaksi sudah berjalan di repositori untuk SQLite dan Postgres. Belum ada yang dirilis, dan nama bisa berubah sebelum v0.1.0. Lihat [Instalasi](/guide/installation#try-the-library).
:::

Ada tiga cara menjalankan query di satu koneksi:

| Method | Pakai kalau |
| --- | --- |
| [`transaction().execute(..)`](/guide/transactions/closure) | Query berhasil atau gagal bersama, dan kamu ingin commit serta rollback diurus untukmu |
| [`start_transaction`](/guide/transactions/manual) | Kamu menentukan sendiri kapan commit atau rollback, atau butuh savepoint, isolation level, atau access mode |
| [`connection`](/guide/transactions/connection) | Query berbagi state sesi, tetapi tidak butuh transaksi |

Snippet di bagian ini berjalan di dalam `async fn` yang mengembalikan `kiseri::Result<()>`. Snippet memakai tabel berikut di SQLite, dan `run_statement` adalah helper dari [Menjalankan query](/guide/running-queries#a-schema-to-run-against):

```rust
use kiseri_sqlite::SqliteDialect;
use kiseri::{Error, Kiseri};
use kiseri_sqlite::SqliteDriver;

let driver = SqliteDriver::in_memory()?;
run_statement(
    &driver,
    "create table wizard (id integer primary key, first_name text not null, last_name text not null)",
)
.await?;
run_statement(
    &driver,
    "create table owl (id integer primary key, name text not null unique, wizard_id integer references wizard (id))",
)
.await?;
let db = Kiseri::new(SqliteDialect::new(driver));
```

[Saat transaksi di-drop](/guide/transactions/dropped) membahas future yang dibatalkan dan transaksi yang keluar dari scope tanpa diakhiri.
