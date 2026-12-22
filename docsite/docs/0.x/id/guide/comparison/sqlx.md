---
title: Kiseri dan SQLx
description: Perbandingan Kiseri dengan SQLx, toolkit untuk SQL tulis tangan yang diperiksa saat kompilasi, dan mana yang cocok untuk pekerjaan apa.
---

# Kiseri dan SQLx

SQLx adalah toolkit yang sudah dirilis untuk SQL tulis tangan, opsional diperiksa oleh macro, dan menyertakan driver serta pool sendiri. Halaman ini menyandingkannya dengan Kiseri, baris demi baris, dan menyebut di mana masing-masing menjadi pilihan yang lebih baik. [Ikhtisar](/guide/comparison/) membahas pilihan lainnya.

Kolom Kiseri menggambarkan v0.7.0, dicek terhadap repositori pada 2026-12-18. Sel bertanda "Direncanakan" belum ada; setiap sel Kiseri lainnya sudah ada di v0.7.0.

Dicek terhadap SQLx 0.9.1 pada 2026-12-12. Setiap sel berasal dari README proyek, rustdoc-nya di docs.rs, atau source-nya pada rilis itu (lihat [Sumber](#sources)). Apa pun yang tidak bisa dipastikan di sana dibuang, bukan ditebak. Versi terus bergerak, jadi cek dokumentasi proyeknya sendiri sebelum memutuskan.

## Menulis query

| | Kiseri 0.7.0 | SQLx |
| --- | --- | --- |
| Pendekatan | Query builder yang membuat tree, dikompilasi per dialect dan dijalankan oleh driver. Terasa familiar kalau kamu mengenal Kysely | SQL tulis tangan, opsional diperiksa oleh macro. `QueryBuilder`-nya menambahkan teks dan meng-bind nilai |
| Cara query ditulis | Method chain dengan nama tabel dan kolom berupa string | String SQL, nilai di-bind dengan `bind` |
| Pemeriksaan saat kompilasi | Opsional: handle `#[derive(Table)]` memeriksa tipe nilai filter dan kedua sisi sebuah join. Builder string tidak diperiksa, dan tipe hasil tidak disimpulkan dari kolom yang kamu pilih | Macro `query!` memeriksa SQL terhadap database development atau cache offline |
| Pilihan dialect saat runtime | Ya: `Kiseri::new` menerima dialect, jadi satu chain dikompilasi untuk SQLite atau Postgres. Dialect memegang driver yang menjalankannya | Driver `Any` memilih database dari skema URL. Selain itu setiap database punya tipenya sendiri |
| Raw SQL | `sql::raw` menerima string literal. Teks dinamis butuh `AssertSqlSafe` yang eksplisit | Hanya `&'static str`. Teks dinamis butuh `AssertSqlSafe` |
| Query sebagai data | Tree operation node yang bisa diperiksa dan ditulis ulang, dan disimpan di query yang sudah dikompilasi. [Plugin](/guide/plugins) menulis ulangnya sebelum dikompilasi | Tidak ada tree: `QueryBuilder` memegang `String` dan argumennya |

## Menjalankan query

| | Kiseri 0.7.0 | SQLx |
| --- | --- | --- |
| Database | SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, dan SQL Server sudah jalan, lainnya di [roadmap](/guide/roadmap#database-support) | PostgreSQL, MySQL, MariaDB, SQLite |
| Async dan runtime | Async. Core tidak butuh runtime. Driver SQLite, Turso, dan DuckDB berjalan di thread sendiri dan tidak butuh runtime; driver Postgres memakai `Runtime` pilihanmu: tokio (default), smol, atau buatanmu sendiri; driver libSQL, MySQL, MariaDB, dan SQL Server hanya berjalan di tokio | Async. tokio atau async-std, dipilih lewat feature |
| Driver | Disertakan sebagai crate terpisah, masing-masing dengan dialect dan drivernya: `kiseri-sqlite` di atas `rusqlite`, `kiseri-postgres` di atas `tokio-postgres` dengan pool sendiri, `kiseri-turso` di atas `turso`, `kiseri-libsql` di atas `libsql`, `kiseri-mysql` di atas `mysql_async` (MySQL dan MariaDB), `kiseri-mssql` di atas `tiberius`, dan `kiseri-duckdb` di atas `duckdb`, lainnya di [roadmap](/guide/roadmap#database-support). Crate SQLite, Postgres, MySQL, SQL Server, dan DuckDB menyimpan driver di balik feature `driver` yang aktif secara default | Disertakan. Driver Postgres dan MySQL sendiri dalam Rust, SQLite lewat `libsqlite3`. Pool ikut disertakan |
| Hasil bertipe | `row.get::<T>` per kolom, dan `#[derive(FromRow)]` dengan `execute_as` dan `stream_as` | Derive `FromRow`, `query_as`, atau record anonim dari `query!` |

## Migration dan tooling

| | Kiseri 0.7.0 | SQLx |
| --- | --- | --- |
| Migration | File SQL dan kode Rust. Satu file memuat kedua arah. Setiap migration berjalan di transaksinya sendiri, dengan checksum | File SQL, ditanamkan dengan `migrate!`. Yang bisa dibalik berupa pasangan `.up.sql` dan `.down.sql` |
| Rollback | Batch terakhir, N terakhir, atau sampai migration tertentu | `sqlx migrate revert`, untuk migration yang bisa dibalik |
| CLI | `kiseri`: migration, seed, perintah database, dan query sekali jalan. Lihat [perintah `kiseri`](/guide/cli) | `sqlx-cli`: `database create`, `migrate`, dan `prepare` untuk cache query offline |
| Kematangan | v0.7.0. Tree, dialect, driver SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, dan SQL Server, schema builder, migrator, dan CLI ada di dalamnya | 0.9.1, terbit 2026-11-18. Belum 1.0 |

## Kapan SQLx lebih baik

Pilih SQLx kalau kamu ingin menulis SQL sendiri dan membiarkan compiler memeriksanya. `query!` meminta database development memvalidasi setiap statement, jadi kamu mendapat SQL yang diperiksa dan hasil bertipe tanpa mempelajari bahasa query, dan sintaks apa pun yang diterima databasemu bisa dipakai. SQLx menyertakan driver dan pool sendiri. Kiseri ditujukan untuk query yang dirakit saat runtime, seperti filter opsional atau satu bentuk query yang dikompilasi untuk dua database, tempat literal SQL tidak cocok. Kiseri tidak memeriksa string SQL saat kompilasi, dan menyerahkan tugas itu ke SQLx.

## Sumber {#sources}

Dicek pada 2026-12-12:

- SQLx 0.9.1: [crates.io](https://crates.io/crates/sqlx), [README](https://github.com/transact-rs/sqlx), [README `sqlx-cli`](https://github.com/transact-rs/sqlx/blob/main/sqlx-cli/README.md), serta source `QueryBuilder` dan `SqlSafeStr` di `sqlx-core`. [Dokumentasi](https://docs.rs/sqlx/0.9.1/sqlx/).

Kolom Kiseri berasal dari repositori pada 2026-12-18 dan rencana proyek sendiri, yang tercantum di [roadmap](/guide/roadmap) dan bisa berubah sebelum apa pun dirilis.
