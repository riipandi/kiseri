---
title: Contoh
description: Contoh yang bisa dijalankan, dikelompokkan per topik, dari query pertama sampai join, transaksi, schema builder, dan migration, beserta cara menjalankannya.
---

# Contoh

:::warning Belum dirilis
Contoh-contoh ini dibuild terhadap repositori. Belum ada yang dirilis, dan nama bisa berubah sebelum v0.1.0. Lihat [Instalasi](/guide/installation#try-the-library).
:::

Repositori menyertakan contoh yang bisa dijalankan di [`examples/`](https://github.com/riipandi/kiseri/tree/main/examples), satu crate per folder. Setiap contoh SQLite membuka database in-memory, membuat tabelnya sendiri, dan mencetak apa yang dikerjakannya, sehingga kode dan outputnya bisa dibaca berdampingan. Setiap contoh juga merupakan package bernama `example-<folder>`, dan foldernya punya `README.md` berisi contoh output.

Clone repositori, lalu jalankan sebuah contoh dari mana saja di dalamnya:

```sh
git clone https://github.com/riipandi/kiseri
cd kiseri
cargo run -p example-sqlite-basic
```

Kelompok disusun dari dasar sampai lanjutan, dan urutan di dalam satu kelompok hanya saran. Kolom Database menunjukkan database yang dipakai contoh itu. Satu-satunya contoh Postgres, `postgres-basic`, membaca `DATABASE_URL` dan mencetak baris skip tanpanya; query builder, schema builder, dan migration terbaca sama di Postgres seperti di contoh SQLite, dengan `PostgresDriver` menggantikan `SqliteDriver` ([Driver Postgres](/guide/drivers/official/postgres)).

## Memulai

| Contoh | Yang dipelajari | Database | Panduan |
| --- | --- | --- | --- |
| [`sqlite-basic`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-basic/src/main.rs) | Membuka database, membuat tabel, menyisipkan row, memilihnya, dan membaca nilai dari sebuah `Row`. | SQLite | [Menjalankan query](/guide/running-queries) |
| [`postgres-basic`](https://github.com/riipandi/kiseri/blob/main/examples/postgres-basic/src/main.rs) | Terhubung ke Postgres, lalu membuat tabel, menyisipkan row, dan memilihnya ke dalam struct dalam satu transaksi. Tanpa `DATABASE_URL` ia mencetak baris skip. | Postgres | [Driver Postgres](/guide/drivers/official/postgres) |

## Query

| Contoh | Yang dipelajari | Database | Panduan |
| --- | --- | --- | --- |
| [`sqlite-filtering-and-sorting`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-filtering-and-sorting/src/main.rs) | Memfilter dengan `and_where`, mengurutkan, membagi halaman dengan `limit` dan `offset`, dan mengambil satu row. | SQLite | [Query builder](/guide/query-builder) |
| [`sqlite-joins`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-joins/src/main.rs) | Menggabungkan tabel dengan alias, mempertahankan row tanpa pasangan lewat left join, dan mengelompokkan dengan `having`. | SQLite | [Query builder](/guide/query-builder) |
| [`sqlite-insert-update-delete`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-insert-update-delete/src/main.rs) | Menulis row, mengambil kembali nilai yang dihasilkan dengan `returning`, dan membaca jumlah yang dilaporkan sebuah write. | SQLite | [Menjalankan query](/guide/running-queries/execute#write-results) |
| [`sqlite-raw-sql`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-raw-sql/src/main.rs) | Memilih cara yang tepat untuk menulis raw SQL, meng-bind atau meng-quote apa pun yang datang dari luar, dan menjalankan statement utuh dengan `execute`. | SQLite | [Query builder](/guide/query-builder/raw-sql) |

## Row dan tipe

| Contoh | Yang dipelajari | Database | Panduan |
| --- | --- | --- | --- |
| [`sqlite-from-row`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-from-row/src/main.rs) | Men-decode row ke struct milikmu dengan `#[derive(FromRow)]` dan atribut field-nya. | SQLite | [Menjalankan query](/guide/running-queries/from-row) |
| [`sqlite-typed-queries`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-typed-queries/src/main.rs) | Query lewat handle `#[derive(Table)]` yang memeriksa tipe nilai filter, join di atasnya, serta insert dan update lewat struct yang dihasilkan. | SQLite | [Typed query](/guide/typed-queries) |
| [`sqlite-value-types`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-value-types/src/main.rs) | Menyimpan nilai JSON, UUID, serta tanggal dan waktu, lalu membacanya kembali sebagai tipe Rust. | SQLite | [Driver SQLite](/guide/drivers/official/sqlite#how-sqlite-stores-values) |

## Transaksi dan streaming

| Contoh | Yang dipelajari | Database | Panduan |
| --- | --- | --- | --- |
| [`sqlite-transactions`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-transactions/src/main.rs) | Commit atau rollback di dalam closure, atau mengakhiri transaksi sendiri dan memakai savepoint. | SQLite | [Transaksi](/guide/transactions) |
| [`sqlite-streaming`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-streaming/src/main.rs) | Membaca hasil besar per potongan dengan `stream`, dan berhenti lebih awal. | SQLite | [Menjalankan query](/guide/running-queries/streams) |

## Schema dan migration

| Contoh | Yang dipelajari | Database | Panduan |
| --- | --- | --- | --- |
| [`sqlite-schema-and-introspection`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-schema-and-introspection/src/main.rs) | Membuat, mengubah, dan menghapus tabel serta index, lalu membaca kembali schema-nya. | SQLite | [Schema builder](/guide/schema) |
| [`sqlite-migrations`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-migrations/src/main.rs) | Menjalankan file migration SQL dan satu migration inline, mengecek `status`, dan me-rollback satu batch. | SQLite | [Menjalankan migration](/guide/migrations/running) |
| [`sqlite-embedded-sql-migrations`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-embedded-sql-migrations/src/main.rs) | Mengompilasi migration SQL ke dalam binary dengan `migrations!`, sehingga tidak butuh file saat dijalankan. | SQLite | [Migration Rust](/guide/migrations/rust#embed-a-folder-with-migrations) |
| [`sqlite-embedded-rust-migrations`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-embedded-rust-migrations/src/main.rs) | Menanamkan migration Rust, salah satunya menjalankan DDL raw, dan sebuah file SQL dari satu folder dengan `migrations!`. | SQLite | [Migration Rust](/guide/migrations/rust) |

## Tooling

| Contoh | Yang dipelajari | Database | Panduan |
| --- | --- | --- | --- |
| [`cli-migrate-runner`](https://github.com/riipandi/kiseri/blob/main/examples/cli-migrate-runner/src/main.rs) | Binary `migrate` yang membuat `kiseri migration:run` dan `kiseri seed:run` bisa menjangkau migration dan seed Rust lewat sebuah runner. | Tidak ada | [Perintah `kiseri`](/guide/cli/migrations#rust-migrations) |

`cli-migrate-runner` bukan panduan database. Ini adalah binary `migrate` yang dijelaskan di [migration Rust lewat runner](/guide/cli/migrations#rust-migrations), dan test CLI memakainya sebagai runner; jalankan dengan `cargo run -p example-cli-migrate-runner -- migration:status`.

Untuk menambahkan contoh, lihat [Berkontribusi](/guide/contributing) (bagian "Adding an example").
