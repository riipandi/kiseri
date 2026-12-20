---
title: Driver resmi
description: "Driver yang disertakan Kiseri, SQLite, Postgres, Turso, libSQL, dan MySQL, perbedaannya, dan database yang direncanakan berikutnya."
---

# Driver resmi

Setiap driver resmi adalah crate yang memuat dialect sebuah database beserta drivernya. Di `kiseri-sqlite`, `kiseri-postgres`, dan `kiseri-mysql` driver berada di balik feature Cargo default `driver`, jadi `default-features = false` menyisakan dialect saja (lihat [pemakaian compile-only](/guide/drivers#compile-only-use-without-the-driver)). `kiseri-turso` dan `kiseri-libsql` tidak punya feature itu: driver adalah inti crate-nya, dan dialect-nya berasal dari `kiseri-sqlite`.

## Tersedia {#available}

- **[SQLite](/guide/drivers/official/sqlite)**, crate `kiseri-sqlite`. Dibangun di atas `rusqlite` dengan SQLite 3.55.0 bawaan. Buka dengan `SqliteDriver::open(path)` atau `SqliteDriver::in_memory()`.
- **[Postgres](/guide/drivers/official/postgres)**, crate `kiseri-postgres`. Dibangun di atas `tokio-postgres` dengan pool sendiri, diuji di Postgres 17, 18, dan 19. Buka dengan `PostgresDriver::connect(url)` atau `PostgresDriver::builder(url)`.
- **[Turso](/guide/drivers/official/turso)**, crate `kiseri-turso`. Database embedded di atas crate `turso`, tulis ulang SQLite dalam Rust, dengan enkripsi, MVCC, dan sinkronisasi dengan Turso Cloud. Buka dengan `TursoDriver::open(path)` atau `TursoDriver::in_memory()`.
- **[libSQL](/guide/drivers/official/libsql)**, crate `kiseri-libsql`. Database `libsql-server` atau Turso Cloud jarak jauh di atas `libsql`, lewat HTTP, dengan pool sendiri. Buka dengan `LibsqlDriver::connect(url, token)` atau `LibsqlDriver::builder(url)`.
- **[MySQL](/guide/drivers/official/mysql)**, crate `kiseri-mysql`, mulai v0.3.0. Dibangun di atas `mysql_async` dengan pool sendiri, diuji di MySQL 8.4 dan 9.7, di tokio. Buka dengan `MysqlDriver::connect(url)` atau `MysqlDriver::builder(url)`. Server MariaDB ditolak sampai v0.4.0.

## Perbedaannya {#how-they-differ}

Setiap driver menjalankan conformance suite yang sama, jadi query, transaksi, stream, pembatalan, dan migration berperilaku sama kecuali yang disebut di daftar ini. Setiap perbedaan disengaja, dan [Membuat driver sendiri](/guide/drivers/building/testing) menunjukkan bagaimana suite mencatatnya.

- **Async runtime.** SQLite dan Turso tidak butuh runtime: koneksinya hidup di thread sendiri, dan executor apa pun bisa dipakai. Postgres berjalan di `Runtime` pilihanmu: tokio (feature default), smol, atau buatanmu sendiri. libSQL dan MySQL hanya berjalan di tokio.
- **Koneksi.** SQLite dan Turso punya satu koneksi yang dipakai bersama semua pemanggil, dan menunggu `acquire_timeout` (5 detik) sebelum `Error::ConnectionBusy`. Postgres punya pool, dua per CPU logis secara default, dan menunggu `wait_timeout` (5 detik). libSQL punya pool 4 koneksi dan juga menunggu `wait_timeout` (5 detik). MySQL punya pool, dua per CPU logis secara default, dan menunggu `wait_timeout` (5 detik) juga.
- **TLS.** Postgres menerima connector pilihanmu lewat feature `tls`, dan libSQL menerimanya lewat `with_database`. MySQL membawa TLS sendiri di balik feature `tls`, dan URL yang memintanya (`require_ssl=true`). SQLite dan Turso membuka file, jadi tidak menerimanya. Client sync Turso membawa TLS sendiri.
- **Transaksi.** Postgres dan MySQL menerapkan isolation level dan access mode; SQLite, Turso, dan libSQL mengabaikannya. MySQL meng-commit statement DDL seketika, jadi perubahan schema tidak bisa di-rollback.
- **`insert_id`.** SQLite, Turso, dan libSQL melaporkan row id terakhir yang di-insert. MySQL melaporkan id pertama dari insert multi-row. Postgres tidak, jadi pakai `returning`; MySQL juga tidak punya `returning`.
- **Query yang di-drop.** Di SQLite, `CancelQuery` dan `KillSession` menghentikan statement, sedangkan `IgnoreQuery` membiarkannya selesai. Turso sama. Di libSQL, query yang di-drop membuang koneksinya dan server menghentikan statement, jadi `IgnoreQuery` tidak bisa membiarkannya selesai. Postgres menjalankan `pg_cancel_backend` atau `pg_terminate_backend` di koneksi kedua dari pool, dan MySQL menjalankan `KILL QUERY` atau `KILL` dari koneksi kedua.
- **Nilai `json`, `uuid`, dan `jiff`.** SQLite menyimpannya sebagai teks, atau blob 16 byte untuk UUID, lalu mem-parse-nya saat dibaca. Postgres mem-bind dan men-decode type kolom aslinya. MySQL mem-bind JSON dan UUID sebagai teks, dan men-decode kolom `json` serta kolom tanggal dan waktu ke varian `Value`-nya.
- **Kode error.** SQLite melaporkan extended result code, Postgres melaporkan SQLSTATE, dan MySQL melaporkan nomor error. Turso dan libSQL tidak melaporkan kode, dan kind kegagalan constraint dibaca dari pesan.

## Direncanakan {#planned}

| Rilis | Database |
| --- | --- |
| v0.4.0 | [MariaDB](/guide/drivers/official/mariadb) |
| v0.6.0 | [DuckDB](/guide/drivers/official/duckdb) |
| v0.7.0 | [MSSQL](/guide/drivers/official/mssql) |
| v0.8.0 | [ClickHouse](/guide/drivers/official/clickhouse) |
| v0.9.0 | [Neon](/guide/drivers/official/neon) |
