---
title: Perbandingan
description: Perbandingan Kiseri dengan SQL tulis tangan di atas driver, SQLx, SeaQuery, dan Diesel, serta mana yang cocok untuk pekerjaan apa.
---

# Perbandingan

Kolom Kiseri menggambarkan v0.8.0, dicek terhadap repositori pada tanggal di bawah. Sel bertanda "Direncanakan" belum ada; setiap sel Kiseri lainnya sudah ada di v0.8.0. Proyek-proyek di sini menyelesaikan masalah yang berbeda: satu memeriksa SQL tulis tangan, satu membangun SQL sebagai tree, satu memberi bahasa query yang bertipe sesuai schema. Pilihan keempat adalah tanpa library sama sekali: SQL ditulis tangan dan dijalankan di driver database. Halaman-halaman ini ada untuk membantumu memilih, dan menyebut di mana masing-masing menjadi pilihan yang lebih baik.

Dicek terhadap SQLx 0.9.1, SeaQuery 1.0.2, dan Diesel 2.4.1 pada 2026-12-12, serta terhadap `rusqlite` 0.44.0 dan `tokio-postgres` 0.7.19 pada 2026-12-14. Setiap sel berasal dari README proyek, rustdoc-nya di docs.rs, atau source-nya pada rilis itu. Apa pun yang tidak bisa dipastikan di sana dibuang, bukan ditebak. Versi terus bergerak, jadi cek dokumentasi proyeknya sendiri sebelum memutuskan.

## Pilihan yang ada

| Halaman | Baca ini kalau |
| --- | --- |
| [SQL tulis tangan](/guide/comparison/raw-sql) | Kamu menimbang Kiseri terhadap string SQL di atas `rusqlite` atau `tokio-postgres`, tanpa builder |
| [SQLx](/guide/comparison/sqlx) | Kamu ingin menulis SQL sendiri dan membiarkan compiler memeriksanya |
| [SeaQuery](/guide/comparison/sea-query) | Kamu ingin query builder yang sudah dirilis dan membuat AST, atau berencana memakai SeaORM |
| [Diesel](/guide/comparison/diesel) | Kamu ingin compiler memeriksa query terhadap schema-mu |

## Sekilas

Setiap halaman memuat perbandingan lengkap beserta sumbernya. Tabel ini versi singkatnya.

| | Kiseri 0.8.0 | SQL tulis tangan | SQLx | SeaQuery | Diesel |
| --- | --- | --- | --- | --- | --- |
| Pendekatan | Query builder yang membuat tree, dikompilasi per dialect dan dijalankan oleh driver | String SQL, dijalankan di crate driver | SQL tulis tangan, opsional diperiksa oleh macro | Query builder yang membuat AST | ORM dan query builder dengan DSL bertipe |
| Pemeriksaan saat kompilasi | Opsional: handle `#[derive(Table)]` memeriksa tipe nilai filter dan kedua sisi sebuah join. Builder string tidak diperiksa, dan tipe hasil tidak disimpulkan dari kolom yang kamu pilih | Tidak ada: bagi compiler Rust, SQL hanyalah string | Macro `query!` memeriksa SQL terhadap database development atau cache offline | Dinamis sejak desain: statement dirakit saat runtime | Compiler memeriksa query dan tipe hasil terhadap schema-mu |
| Database | SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, dan SQL Server sudah jalan, lainnya di [roadmap](/guide/roadmap#database-support) | Satu crate per database: `rusqlite` untuk SQLite, `tokio-postgres` untuk Postgres | PostgreSQL, MySQL, MariaDB, SQLite | MySQL, Postgres, SQLite. SQL Server lewat SeaORM X | PostgreSQL, MySQL, SQLite, MariaDB |
| Async | Async. Core tidak butuh runtime. Driver SQLite, Turso, dan DuckDB berjalan di thread sendiri dan tidak butuh runtime; driver Postgres memakai `Runtime` pilihanmu: tokio (default), smol, atau buatanmu sendiri; driver libSQL, MySQL, MariaDB, dan SQL Server hanya berjalan di tokio | `rusqlite` sinkron; `tokio-postgres` async | Async. tokio atau async-std, dipilih lewat feature | Tidak ada: hanya membangun SQL dan parameter dan tidak menjalankan apa pun | `diesel` sinkron. `diesel-async` menambahkan koneksi async |
| Driver | Disertakan sebagai crate terpisah: `kiseri-sqlite` di atas `rusqlite`, `kiseri-postgres` di atas `tokio-postgres` dengan pool sendiri, `kiseri-turso` di atas `turso`, `kiseri-libsql` di atas `libsql`, `kiseri-mysql` di atas `mysql_async` (MySQL dan MariaDB), `kiseri-mssql` di atas `tiberius`, serta `kiseri-duckdb` di atas `duckdb` | Crate driver adalah seluruh alatnya | Disertakan. Pool ikut disertakan | Bawa sendiri | Disertakan. Membungkus library C `libpq`, `libmysqlclient`, dan `libsqlite3` |
| Migration | File SQL dan kode Rust. Satu file memuat kedua arah. Setiap migration berjalan di transaksinya sendiri, dengan checksum | Tidak ada di kedua crate driver | File SQL, ditanamkan dengan `migrate!` | Tidak ada di SeaQuery. `sea-orm-migration` milik SeaORM menulis migration dalam Rust | `diesel_migrations`: satu folder per migration dengan `up.sql` dan `down.sql`, atau kode Rust |
| Kematangan | v0.8.0 | `rusqlite` 0.44.0, `tokio-postgres` 0.7.19 | 0.9.1, terbit 2026-11-18. Belum 1.0 | 1.0.2, terbit 2026-08-12 | 2.4.1, terbit 2026-12-04 |

Kolom Kiseri berasal dari repositori pada 2026-12-18 dan rencana proyek sendiri, yang tercantum di [roadmap](/guide/roadmap) dan bisa berubah sebelum apa pun dirilis.
