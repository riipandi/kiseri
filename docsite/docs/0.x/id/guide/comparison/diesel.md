---
title: Kiseri dan Diesel
description: Perbandingan Kiseri dengan Diesel, ORM dan query builder yang bertipe sesuai schema, dan mana yang cocok untuk pekerjaan apa.
---

# Kiseri dan Diesel

Diesel adalah ORM dan query builder yang sudah dirilis, dengan DSL bertipe di atas schema yang dihasilkan, dan menyertakan driver, migration, serta CLI sendiri. Halaman ini menyandingkannya dengan Kiseri, baris demi baris, dan menyebut di mana masing-masing menjadi pilihan yang lebih baik. [Ikhtisar](/guide/comparison/) membahas pilihan lainnya.

Kolom Kiseri menggambarkan v0.8.0, dicek terhadap repositori pada 2026-12-18. Sel bertanda "Direncanakan" belum ada; setiap sel Kiseri lainnya sudah ada di v0.8.0.

Dicek terhadap Diesel 2.4.1 pada 2026-12-12. Setiap sel berasal dari README proyek, rustdoc-nya di docs.rs, atau source-nya pada rilis itu (lihat [Sumber](#sources)). Apa pun yang tidak bisa dipastikan di sana dibuang, bukan ditebak. Versi terus bergerak, jadi cek dokumentasi proyeknya sendiri sebelum memutuskan.

## Menulis query

| | Kiseri 0.8.0 | Diesel |
| --- | --- | --- |
| Pendekatan | Query builder yang membuat tree, dikompilasi per dialect dan dijalankan oleh driver. Terasa familiar kalau kamu mengenal Kysely | ORM dan query builder dengan DSL bertipe |
| Cara query ditulis | Method chain dengan nama tabel dan kolom berupa string | `users::table.filter(...)` di atas modul schema yang dihasilkan |
| Pemeriksaan saat kompilasi | Opsional: handle `#[derive(Table)]` memeriksa tipe nilai filter dan kedua sisi sebuah join. Builder string tidak diperiksa, dan tipe hasil tidak disimpulkan dari kolom yang kamu pilih | Compiler memeriksa query dan tipe hasil terhadap schema-mu |
| Pilihan dialect saat runtime | Ya: `Kiseri::new` menerima dialect, jadi satu chain dikompilasi untuk SQLite atau Postgres. Dialect memegang driver yang menjalankannya | `#[derive(MultiConnection)]` membuat enum koneksi ke database yang berbeda. Selain itu backend adalah sebuah tipe |
| Raw SQL | `sql::raw` menerima string literal. Teks dinamis butuh `AssertSqlSafe` yang eksplisit | `sql_query`, dengan nilai di-bind lewat `bind` |
| Query sebagai data | Tree operation node yang bisa diperiksa dan ditulis ulang, dan disimpan di query yang sudah dikompilasi. [Plugin](/guide/plugins) menulis ulangnya sebelum dikompilasi | Diperluas lewat trait, termasuk backend pihak ketiga |

## Menjalankan query

| | Kiseri 0.8.0 | Diesel |
| --- | --- | --- |
| Database | SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, dan SQL Server sudah jalan, lainnya di [roadmap](/guide/roadmap#database-support) | PostgreSQL, MySQL, SQLite, MariaDB |
| Async dan runtime | Async. Core tidak butuh runtime. Driver SQLite, Turso, dan DuckDB berjalan di thread sendiri dan tidak butuh runtime; driver Postgres memakai `Runtime` pilihanmu: tokio (default), smol, atau buatanmu sendiri; driver libSQL, MySQL, MariaDB, dan SQL Server hanya berjalan di tokio | `diesel` sinkron. `diesel-async`, di repositori Diesel, menambahkan koneksi async |
| Driver | Disertakan sebagai crate terpisah, masing-masing dengan dialect dan drivernya: `kiseri-sqlite` di atas `rusqlite`, `kiseri-postgres` di atas `tokio-postgres` dengan pool sendiri, `kiseri-turso` di atas `turso`, `kiseri-libsql` di atas `libsql`, `kiseri-mysql` di atas `mysql_async` (MySQL dan MariaDB), `kiseri-mssql` di atas `tiberius`, dan `kiseri-duckdb` di atas `duckdb`, lainnya di [roadmap](/guide/roadmap#database-support). Crate SQLite, Postgres, MySQL, SQL Server, dan DuckDB menyimpan driver di balik feature `driver` yang aktif secara default | Disertakan. Membungkus library C `libpq`, `libmysqlclient`, dan `libsqlite3`, yang bisa dibundel |
| Hasil bertipe | `row.get::<T>` per kolom, dan `#[derive(FromRow)]` dengan `execute_as` dan `stream_as` | Derive `Queryable`, `Selectable`, dan `QueryableByName` |

## Migration dan tooling

| | Kiseri 0.8.0 | Diesel |
| --- | --- | --- |
| Migration | File SQL dan kode Rust. Satu file memuat kedua arah. Setiap migration berjalan di transaksinya sendiri, dengan checksum | `diesel_migrations`: satu folder per migration dengan `up.sql` dan `down.sql`, atau kode Rust. Masing-masing berjalan di transaksinya sendiri secara default |
| Rollback | Batch terakhir, N terakhir, atau sampai migration tertentu | `diesel migration revert` menjalankan `down.sql` terbaru. `redo` membalik lalu menerapkannya lagi |
| CLI | `kiseri`: migration, seed, perintah database, dan query sekali jalan. Lihat [perintah `kiseri`](/guide/cli) | `diesel_cli`: `setup`, `migration`, `database`, dan `print-schema` |
| Kematangan | v0.8.0. Tree, dialect, driver SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, dan SQL Server, schema builder, migrator, dan CLI ada di dalamnya | 2.4.1, terbit 2026-12-04 |

## Kapan Diesel lebih baik

Pilih Diesel kalau kamu ingin compiler memeriksa query terhadap schema-mu, lengkap dengan tool migration dan CLI yang mencetak schema itu. Diesel adalah toolkit bergaya ORM, dan DSL bertipenya menolak kolom atau tipe yang salah sebelum program berjalan. Ketelitian itu dibayar dengan modul schema yang dihasilkan dan API yang sarat tipe. Kiseri mulai dari ujung yang berlawanan: builder tanpa tipe yang sudah lengkap dengan sendirinya, dengan lapisan bertipe opsional, ditulis dari databasemu oleh `kiseri schema:generate`, yang memeriksa tipe nilai filter dan membangun query yang sama.

## Sumber {#sources}

Dicek pada 2026-12-12:

- Diesel 2.4.1: [crates.io](https://crates.io/crates/diesel), [README](https://github.com/diesel-rs/diesel), [dokumentasi](https://docs.rs/diesel/2.4.1/diesel/) (termasuk [`MultiConnection`](https://docs.rs/diesel/2.4.1/diesel/derive.MultiConnection.html)), [`diesel_migrations` 2.4.0](https://docs.rs/diesel_migrations/2.4.0/diesel_migrations/), dan [README `diesel_cli`](https://github.com/diesel-rs/diesel/blob/main/diesel_cli/README.md).

Kolom Kiseri berasal dari repositori pada 2026-12-18 dan rencana proyek sendiri, yang tercantum di [roadmap](/guide/roadmap) dan bisa berubah sebelum apa pun dirilis.
