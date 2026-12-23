---
title: Kiseri dan SeaQuery
description: Perbandingan Kiseri dengan SeaQuery, query builder yang membangun SQL dan menyerahkan eksekusinya kepadamu, dan mana yang cocok untuk pekerjaan apa.
---

# Kiseri dan SeaQuery

SeaQuery adalah query builder yang sudah dirilis, membuat AST, dan tidak menjalankan apa pun, serta menjadi dasar SeaORM. Halaman ini menyandingkannya dengan Kiseri, baris demi baris, dan menyebut di mana masing-masing menjadi pilihan yang lebih baik. [Ikhtisar](/guide/comparison/) membahas pilihan lainnya.

Kolom Kiseri menggambarkan v0.8.0, dicek terhadap repositori pada 2026-12-18. Sel bertanda "Direncanakan" belum ada; setiap sel Kiseri lainnya sudah ada di v0.8.0.

Dicek terhadap SeaQuery 1.0.2 pada 2026-12-12. Setiap sel berasal dari README proyek, rustdoc-nya di docs.rs, atau source-nya pada rilis itu (lihat [Sumber](#sources)). Apa pun yang tidak bisa dipastikan di sana dibuang, bukan ditebak. Versi terus bergerak, jadi cek dokumentasi proyeknya sendiri sebelum memutuskan.

## Menulis query

| | Kiseri 0.8.0 | SeaQuery |
| --- | --- | --- |
| Pendekatan | Query builder yang membuat tree, dikompilasi per dialect dan dijalankan oleh driver. Terasa familiar kalau kamu mengenal Kysely | Query builder yang membuat AST. Dasar SeaORM |
| Cara query ditulis | Method chain dengan nama tabel dan kolom berupa string | Method chain dengan `Expr`, serta string atau tipe `Iden` untuk nama |
| Pemeriksaan saat kompilasi | Opsional: handle `#[derive(Table)]` memeriksa tipe nilai filter dan kedua sisi sebuah join. Builder string tidak diperiksa, dan tipe hasil tidak disimpulkan dari kolom yang kamu pilih | Dinamis sejak desain: statement dirakit saat runtime |
| Pilihan dialect saat runtime | Ya: `Kiseri::new` menerima dialect, jadi satu chain dikompilasi untuk SQLite atau Postgres. Dialect memegang driver yang menjalankannya | Statement netral terhadap backend: berikan `PostgresQueryBuilder` atau backend lain ke `build` |
| Method filter | `and_where`, dan panggilan kedua digabung dengan `and`. Lihat [Kenapa `and_where`](/guide/query-builder#why-and_where) | `and_where`, yang juga menggabungkan dengan `and` |
| Raw SQL | `sql::raw` menerima string literal. Teks dinamis butuh `AssertSqlSafe` yang eksplisit | Ekspresi kustom dengan `Expr::cust_with_values`, dan macro `raw_query!` dengan parameter bernama |
| Query sebagai data | Tree operation node yang bisa diperiksa dan ditulis ulang, dan disimpan di query yang sudah dikompilasi. [Plugin](/guide/plugins) menulis ulangnya sebelum dikompilasi | AST. Feature `audit` melaporkan tabel mana yang dibaca dan ditulis sebuah statement |

## Menjalankan query

| | Kiseri 0.8.0 | SeaQuery |
| --- | --- | --- |
| Database | SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, dan SQL Server sudah jalan, lainnya di [roadmap](/guide/roadmap#database-support) | MySQL, Postgres, SQLite. SQL Server lewat SeaORM X |
| Async dan runtime | Async. Core tidak butuh runtime. Driver SQLite, Turso, dan DuckDB berjalan di thread sendiri dan tidak butuh runtime; driver Postgres memakai `Runtime` pilihanmu: tokio (default), smol, atau buatanmu sendiri; driver libSQL, MySQL, MariaDB, dan SQL Server hanya berjalan di tokio | Tidak ada: hanya membangun SQL dan parameter dan tidak menjalankan apa pun |
| Driver | Disertakan sebagai crate terpisah, masing-masing dengan dialect dan drivernya: `kiseri-sqlite` di atas `rusqlite`, `kiseri-postgres` di atas `tokio-postgres` dengan pool sendiri, `kiseri-turso` di atas `turso`, `kiseri-libsql` di atas `libsql`, `kiseri-mysql` di atas `mysql_async` (MySQL dan MariaDB), `kiseri-mssql` di atas `tiberius`, dan `kiseri-duckdb` di atas `duckdb`, lainnya di [roadmap](/guide/roadmap#database-support). Crate SQLite, Postgres, MySQL, SQL Server, dan DuckDB menyimpan driver di balik feature `driver` yang aktif secara default | Bawa sendiri. Terintegrasi dengan SQLx, `postgres`, dan `rusqlite` |
| Hasil bertipe | `row.get::<T>` per kolom, dan `#[derive(FromRow)]` dengan `execute_as` dan `stream_as` | Tidak ada di SeaQuery. SeaORM memetakan row ke entity |

## Migration dan tooling

| | Kiseri 0.8.0 | SeaQuery |
| --- | --- | --- |
| Migration | File SQL dan kode Rust. Satu file memuat kedua arah. Setiap migration berjalan di transaksinya sendiri, dengan checksum | Tidak ada di SeaQuery. `sea-orm-migration` milik SeaORM menulis migration dalam Rust, dengan `up` dan `down` |
| Rollback | Batch terakhir, N terakhir, atau sampai migration tertentu | `migrate down`, atau `-n` untuk N terakhir, dari `sea-orm-cli` |
| CLI | `kiseri`: migration, seed, perintah database, dan query sekali jalan. Lihat [perintah `kiseri`](/guide/cli) | Tidak ada di SeaQuery. `sea-orm-cli` menjalankan migration dan menghasilkan entity |
| Kematangan | v0.8.0. Tree, dialect, driver SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, dan SQL Server, schema builder, migrator, dan CLI ada di dalamnya | 1.0.2, terbit 2026-08-12 |

## Kapan SeaQuery lebih baik

Pilih SeaQuery kalau kamu menginginkan query builder dinamis yang sudah dirilis sekarang, atau berencana memakai SeaORM, yang dibangun di atasnya. SeaQuery membangun statement sebagai AST untuk MySQL, Postgres, dan SQLite, mencakup statement schema seperti create dan alter table, dan menyerahkan eksekusi ke driver yang sudah kamu pakai. Kiseri punya pandangan tree-first yang sama dan berbeda dalam cakupan: Kiseri menyertakan executor, driver, transaksi, schema builder, dan migrator bersama builder, ditambah CLI dan plugin, dengan SQLite, Postgres, Turso, dan libSQL sebagai database yang berjalan sekarang.

## Sumber {#sources}

Dicek pada 2026-12-12:

- SeaQuery 1.0.2: [crates.io](https://crates.io/crates/sea-query), [README](https://github.com/SeaQL/sea-query), dan [dokumentasinya](https://docs.rs/sea-query/1.0.2/sea_query/). Untuk migration, [`sea-orm-migration`](https://crates.io/crates/sea-orm-migration) 2.0.4 dan [README](https://github.com/SeaQL/sea-orm/tree/master/sea-orm-migration)-nya.

Kolom Kiseri berasal dari repositori pada 2026-12-18 dan rencana proyek sendiri, yang tercantum di [roadmap](/guide/roadmap) dan bisa berubah sebelum apa pun dirilis.
