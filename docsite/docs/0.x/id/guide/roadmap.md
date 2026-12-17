---
title: Roadmap
description: Urutan pembangunan Kiseri, langkah mana yang sudah masuk repositori, dan apa yang direncanakan berikutnya.
---

# Roadmap

Urutannya adalah urutan pengerjaan, dan setiap langkah dibangun di atas langkah sebelumnya. Langkah 1 sampai 6 sudah masuk repositori dan belum dirilis (rilis pertama adalah v0.1.0).

1. **Query tree dan compiler SQL.** Selesai, belum dirilis. Tree yang dihasilkan setiap builder, dan compiler untuk SQLite dan Postgres (masing-masing di crate drivernya), diuji terhadap kumpulan SQL yang diharapkan untuk tiap dialect. Lihat [query builder](/guide/query-builder).
2. **Menjalankan query.** Selesai, belum dirilis. Driver untuk SQLite dan Postgres, row dan `#[derive(FromRow)]`, transaksi dengan savepoint, stream, dan pembatalan query. Lihat [menjalankan query](/guide/running-queries), [transaksi](/guide/transactions), [driver](/guide/drivers), [error](/guide/operations/errors), dan [pembatalan](/guide/operations/cancellation). Driver Turso dan libSQL menyusul setelah SQLite dan Postgres lengkap.
3. **Schema builder dan migration.** Selesai, belum dirilis. Buat, ubah, dan drop tabel serta index dari Rust, baca tabel dan kolom database, dan jalankan migration dari file SQL atau dari kode Rust, dalam batch dengan checksum dan lock di Postgres. Lihat [schema builder](/guide/schema) dan [migration](/guide/migrations).
4. **Perintah `kiseri`.** Selesai, belum dirilis. Migration, seed, database, dan query sekali jalan dari terminal, dikonfigurasi lewat `kiseri.toml` dan environment, dengan migration Rust dan seed Rust yang dijalankan lewat binary-mu sendiri. Lihat [perintah `kiseri`](/guide/cli). Belum ada di dalamnya: TLS ke Postgres, serta Turso dan libSQL.
5. **Permukaan query yang lebih luas.** Selesai, belum dirilis. Join dengan beberapa kondisi dan lateral join, function, aggregate, window function dan `case`, set operation, common table expression, `on_conflict`, JSON path dan helper, `merge_into` di Postgres, dan [plugin](/guide/plugins) (`WithSchema`, `CamelCase`, `ParseJsonResults`, `DeduplicateJoins`). Lihat [query builder](/guide/query-builder) dan [batasan](/guide/limitations).
6. **Lapisan bertype yang opsional.** Selesai, belum dirilis. `#[derive(Table)]` memberi handle tabel dan kolom yang memeriksa type nilai filter dan join, struct `New` dan `Patch` untuk insert dan update, dan `kiseri schema:generate` menulis struct dari databasemu. Query builder tanpa type tetap lengkap dengan sendirinya. Lihat [typed query](/guide/typed-queries) dan [perintah schema](/guide/cli/schema).

## Dukungan database {#database-support}

v0.1.0 mendukung SQLite dan Postgres. Database lain menyusul, satu rilis demi satu rilis:

| Rilis | Database |
| --- | --- |
| v0.2.0 | Turso, libSQL |
| v0.3.0 | MySQL, MariaDB |
| v0.4.0 | DuckDB |
| v0.5.0 | MSSQL |
| v0.6.0 | ClickHouse |
| v0.7.0 | Neon |

Ini target, bukan janji: tiap driver diriset dulu sebelum dibangun, dan hasil risetnya bisa menggeser jadwalnya.

## Belum dijadwalkan {#not-scheduled-yet}

Hal-hal ini belum punya target rilis. Masing-masing menunggu sebuah keputusan, dan tidak ada yang dijanjikan untuk rilis tertentu.

- **View, schema, tipe kustom, dan komentar di schema builder.** Builder mencakup tabel dan index. Sampai builder-nya bertambah, jalankan SQL itu sebagai [statement raw](/guide/query-builder/raw-sql#run-a-statement), atau tulis di file [migration SQL](/guide/migrations/sql), yang mengirim setiap statement apa adanya.
- **TLS di perintah `kiseri`.** Feature `tls` milik library sudah berfungsi ([driver Postgres](/guide/drivers/official/postgres#tls)). Perintahnya terhubung tanpa enkripsi, karena TLS butuh crate yang tidak disertakan binary. Untuk server jarak jauh, pakai SSH tunnel atau jaringan privat.
- **Lebih banyak tipe nilai Postgres.** `numeric` saat ini dibaca sebagai teks. Array, `interval`, dan `inet` gagal di-decode: cast kolomnya ke `text` di query, atau jangan sertakan. Lihat [Men-decode nilai](/guide/drivers/official/postgres#decoding-values).

Ikuti perkembangannya di [repositori](https://github.com/riipandi/kiseri) dan [catatan rilis](/releases).
