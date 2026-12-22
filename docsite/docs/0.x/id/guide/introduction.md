---
title: Pengantar
description: Apa itu Kiseri, untuk siapa, dan sejauh mana proyek ini berjalan.
---

# Pengantar

Kiseri adalah query builder SQL untuk Rust. Kamu menyusun query dengan method chain, Kiseri mengubahnya menjadi tree, lalu sebuah dialect mengompilasi tree itu menjadi SQL dengan parameter yang di-bind. Tidak ada ORM dan tidak ada query tersembunyi: SQL yang kamu dapat adalah SQL yang kamu minta.

Kiseri netral soal runtime dan database, dengan dua catatan yang berlaku saat ini. `kiseri`, core-nya, dan `kiseri-sqlite` tidak butuh runtime async, sedangkan driver Postgres berjalan di runtime pilihanmu: tokio atau smol, atau runtime lain yang mengimplementasikan trait `Runtime`-nya. Kode Kiseri sendiri ditulis dalam Rust dan setiap crate Kiseri melarang `unsafe`, tetapi `kiseri-sqlite` menautkan library C SQLite lewat `rusqlite` (feature `bundled`), dan dependency bisa saja memakai `unsafe` sendiri.

:::note Status
Kiseri v0.6.0 punya query builder, dialect SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, dan SQL Server, serta driver yang menjalankan query di semuanya: query berjalan di dalam transaksi, men-stream row-nya, di-decode ke struct milikmu, dan dibatalkan saat future-nya di-drop. Schema builder, introspeksi schema, dan migration juga sudah berjalan di kedelapan database, dan perintah `kiseri` menjalankan migration, seed, dan query sekali jalan dari terminal. Di bawah 1.0, rilis yang mengubah API menaikkan nomor minor. Halaman dan fitur yang belum dibuat ditandai **Direncanakan**.
:::

## Untuk siapa

- Developer Rust yang ingin menulis query berbentuk SQL tanpa menyambung string dan tanpa ORM.
- Tim yang sudah mengenal [Kysely](https://github.com/kysely-org/kysely): builder-nya terasa familiar, hanya saja di layanan Rust.
- Proyek yang berjalan di lebih dari satu database (saat ini SQLite atau Postgres, dan lainnya ada di [roadmap](/guide/roadmap#database-support)) dan butuh satu query yang dikompilasi untuk masing-masing.

## Prinsip

- **Nama yang familiar.** Method builder memakai nama yang sudah kamu kenal dari SQL dan Kysely, dalam snake_case: `select_from`, `inner_join`, `on_conflict`. Perbedaan yang disengaja punya alasan, dan alasannya dicatat.
- **SQL tetap terlihat.** Setiap query bisa dikompilasi dan diperiksa tanpa database. Tidak ada query implisit, lazy loading, atau identity map.
- **Aman sejak desain.** Nilai selalu di-bind sebagai parameter dan identifier selalu di-quote. Raw SQL tersedia, dan namanya sudah menyatakan itu.
- **Dialect adalah plugin, bukan fork.** Satu query tree dikompilasi ke setiap dialect: SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, dan SQL Server. Menambah driver tidak pernah berarti menyalin compiler.
- **Tanpa tipe tetap bisa, bertipe itu opsional.** Builder dinamis sudah lengkap dengan sendirinya. Lapisan bertipe, yaitu struct `#[derive(Table)]` yang kamu tulis atau buat dari schema, memeriksa tipe nilai sebuah filter dan membangun query yang sama. Lihat [Typed query](/guide/typed-queries).

## Yang tidak dilakukan Kiseri

- Kiseri bukan ORM: tidak ada relasi, pelacakan perubahan, atau siklus hidup model.
- Kiseri tidak memeriksa string SQL tulis tangan saat kompilasi.
- Kiseri belum mendukung database selain SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, dan SQL Server. [Roadmap](/guide/roadmap#database-support) menetapkan target rilis untuk tiap database berikutnya.

## Ucapan terima kasih

Kiseri dibangun di atas gagasan dari proyek open source berikut:

- **[Kysely](https://github.com/kysely-org/kysely)** karya Sami Koskimäki dan kontributor (MIT): acuan desainnya, mulai dari query tree yang dikompilasi per dialect dan nama method builder sampai plugin, migrator, dan introspeksi.
- **[SQLx](https://github.com/transact-rs/sqlx)** (MIT atau Apache-2.0): atribut `#[derive(FromRow)]`, `AssertSqlSafe` untuk SQL mentah, dan migration yang disematkan saat kompilasi.
- **[SeaQuery](https://github.com/SeaQL/sea-query)** (MIT atau Apache-2.0): `and_where` sebagai method filter, karena `where` adalah keyword Rust.
- **[Laravel for Rust](https://github.com/laravel/rust-framework)** (MIT): perintah CLI ber-namespace seperti `migration:run`, batch migration yang di-rollback bersama, dan saklar transaksi per migration.

## Selanjutnya

- [Perbandingan](/guide/comparison/) menyandingkan Kiseri dengan SQL tulis tangan, SQLx, SeaQuery, dan Diesel.
- [Instalasi](/guide/installation) memuat channel instalasi CLI, daftar crate, dan cara menambahkan Kiseri ke proyek.
- [Perintah `kiseri`](/guide/cli) adalah referensi untuk setiap perintah dan flag.
- [Query builder](/guide/query-builder) menunjukkan cara query dikompilasi, lengkap dengan SQL yang dihasilkan.
- [Menjalankan query](/guide/running-queries) menjalankan sebuah query dan membaca row-nya. Setelah itu ada [transaksi](/guide/transactions), [driver](/guide/drivers), [error](/guide/operations/errors), [pembatalan](/guide/operations/cancellation), dan [logging](/guide/operations/logging).
- [Batasan](/guide/limitations) memuat apa yang belum bisa dilakukan Kiseri.
- [Roadmap](/guide/roadmap) memuat apa yang dikerjakan lebih dulu.
