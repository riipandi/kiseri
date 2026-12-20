---
title: Schema builder
description: "Buat, ubah, dan hapus tabel serta index dari Rust, dan baca tabel dan kolom sebuah database: builder-nya, dan halaman untuk masing-masing."
---

# Schema builder

`db.schema()` memulai statement yang mengubah struktur database: `create_table`, `alter_table`, `drop_table`, `create_index`, dan `drop_index`. Cara kerjanya seperti query builder. Builder menerima `self` dan mengembalikan builder berikutnya, `compile()` memberi SQL, dan `execute()` menjalankannya.

Snippet di bagian ini berjalan di dalam `async fn` yang mengembalikan `kiseri::Result<()>`, pada database SQLite in-memory. Snippet yang menampilkan Postgres atau MySQL akan menyebutkannya. Untuk mengubah schema sebagai bagian dari sebuah rilis, taruh pemanggilan ini di dalam [migration](/guide/migrations).

```rust
use kiseri::Kiseri;
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory()?));
```

| Halaman | Baca ini kalau |
| --- | --- |
| [Tabel](/guide/schema/tables) | Kamu membuat, mengubah, atau menghapus tabel, memilih tipe data dan nilai default, melihat SQL hasil kompilasi, atau menjalankan DDL dalam transaksi |
| [Index](/guide/schema/indexes) | Kamu membuat atau menghapus index, menjadikannya unique, partial, atau index ekspresi |
| [Membaca schema](/guide/schema/introspection) | Kamu mencantumkan tabel, view, dan kolom yang dimiliki sebuah database |

## Yang belum ada

Builder mencakup tabel dan index. View, schema, tipe kustom, dan komentar ada di [roadmap](/guide/roadmap#not-scheduled-yet); sampai saat itu, jalankan SQL-nya sebagai [statement raw](/guide/query-builder/raw-sql#run-a-statement), tulis di file [migration SQL](/guide/migrations/sql), yang mengirim setiap statement apa adanya, atau jalankan dengan [`kiseri sql`](/guide/cli/sql). `modify_column`, `add_index`, dan `unsigned` adalah opsi MySQL yang bisa dikompilasi setelah dialeknya hadir di v0.3.0: lihat [Kolom MySQL](/guide/schema/tables#mysql-columns) dan [Index MySQL](/guide/schema/indexes#mysql-indexes). SQLite dan Postgres menolaknya dengan `UnsupportedClause`. Opsi yang hanya ada di SQL Server tidak disertakan.
