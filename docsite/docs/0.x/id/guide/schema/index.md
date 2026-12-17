---
title: Schema builder
description: "Buat, ubah, dan hapus tabel serta index dari Rust, dan baca tabel dan kolom sebuah database: builder-nya, dan halaman untuk masing-masing."
---

# Schema builder

:::warning Belum dirilis
Schema builder sudah berjalan di repositori untuk SQLite dan Postgres. Belum ada yang dirilis: crate di crates.io (0.0.0) belum punya API, jadi kamu perlu [checkout lokal](/guide/installation#try-the-library). Nama dan signature bisa berubah sebelum v0.1.0.
:::

`db.schema()` memulai statement yang mengubah struktur database: `create_table`, `alter_table`, `drop_table`, `create_index`, dan `drop_index`. Cara kerjanya seperti query builder. Builder menerima `self` dan mengembalikan builder berikutnya, `compile()` memberi SQL, dan `execute()` menjalankannya.

Snippet di bagian ini berjalan di dalam `async fn` yang mengembalikan `kiseri::Result<()>`, pada database SQLite in-memory. Snippet yang menampilkan Postgres akan menyebutkannya. Untuk mengubah schema sebagai bagian dari sebuah rilis, taruh pemanggilan ini di dalam [migration](/guide/migrations).

```rust
use kiseri::Kiseri;
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory()?));
```

| Halaman | Baca ini kalau |
| --- | --- |
| [Tabel](/guide/schema/tables) | Kamu membuat, mengubah, atau menghapus tabel, memilih tipe data dan nilai default, melihat SQL hasil kompilasi, atau menjalankan DDL dalam transaksi |
| [Index](/guide/schema/indexes) | Kamu membuat atau menghapus index, menjadikannya unique, partial, atau concurrent |
| [Membaca schema](/guide/schema/introspection) | Kamu mencantumkan tabel, view, dan kolom yang dimiliki sebuah database |

## Yang belum ada

Builder mencakup tabel dan index. View, schema, tipe kustom, dan komentar ada di [roadmap](/guide/roadmap#not-scheduled-yet); sampai saat itu, jalankan SQL-nya sebagai [statement raw](/guide/query-builder/raw-sql#run-a-statement), tulis di file [migration SQL](/guide/migrations/sql), yang mengirim setiap statement apa adanya, atau jalankan dengan [`kiseri sql`](/guide/cli/sql). Opsi yang hanya ada di MySQL dan SQL Server tidak disertakan.
