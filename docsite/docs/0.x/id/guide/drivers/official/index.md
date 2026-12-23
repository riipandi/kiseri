---
title: Driver resmi
description: "Driver yang disertakan Kiseri, SQLite, Postgres, Turso, libSQL, MySQL, MariaDB, DuckDB, dan SQL Server, dengan Neon di driver Postgres, perbedaannya, dan database yang direncanakan berikutnya."
---

# Driver resmi

Setiap driver resmi adalah crate yang memuat dialect sebuah database beserta drivernya. Di `kiseri-sqlite`, `kiseri-postgres`, `kiseri-mysql`, `kiseri-mssql`, dan `kiseri-duckdb` driver berada di balik feature Cargo default `driver`, jadi `default-features = false` menyisakan dialect saja (lihat [pemakaian compile-only](/guide/drivers#compile-only-use-without-the-driver)). `kiseri-turso` dan `kiseri-libsql` tidak punya feature itu: driver adalah inti crate-nya, dan dialect-nya berasal dari `kiseri-sqlite`.

## Tersedia {#available}

- **[SQLite](/guide/drivers/official/sqlite)**, crate `kiseri-sqlite`. Dibangun di atas `rusqlite` dengan SQLite 3.55.0 bawaan. Buka dengan `SqliteDriver::open(path)` atau `SqliteDriver::in_memory()`.
- **[Postgres](/guide/drivers/official/postgres)**, crate `kiseri-postgres`. Dibangun di atas `tokio-postgres` dengan pool sendiri, diuji di Postgres 17, 18, dan 19. Buka dengan `PostgresDriver::connect(url)` atau `PostgresDriver::builder(url)`.
- **[Neon](/guide/drivers/official/neon)**, di crate yang sama, `kiseri-postgres`, di balik feature `neon`. Postgres yang di-hosting, di endpoint direct dan pooled, dengan TLS bawaan.
- **[Turso](/guide/drivers/official/turso)**, crate `kiseri-turso`. Database embedded di atas crate `turso`, tulis ulang SQLite dalam Rust, dengan enkripsi, MVCC, dan sinkronisasi dengan Turso Cloud. Buka dengan `TursoDriver::open(path)` atau `TursoDriver::in_memory()`.
- **[libSQL](/guide/drivers/official/libsql)**, crate `kiseri-libsql`. Database `libsql-server` atau Turso Cloud jarak jauh di atas `libsql`, lewat HTTP, dengan pool sendiri. Buka dengan `LibsqlDriver::connect(url, token)` atau `LibsqlDriver::builder(url)`.
- **[MySQL](/guide/drivers/official/mysql)**, crate `kiseri-mysql`. Dibangun di atas `mysql_async` dengan pool sendiri, diuji di MySQL 8.4 dan 9.7, di tokio. Buka dengan `MysqlDriver::connect(url)` atau `MysqlDriver::builder(url)`.
- **[MariaDB](/guide/drivers/official/mariadb)**, di crate yang sama, `kiseri-mysql`, dengan dialect sendiri, diuji di MariaDB 10.11, 11.4, dan 11.8. `kiseri_mysql::connect(url).await` membaca flavor servernya dan mengembalikan dialect yang cocok.
- **[DuckDB](/guide/drivers/official/duckdb)**, crate `kiseri-duckdb`. Database analitik embedded di atas crate `duckdb` dengan DuckDB 2.0.1 bawaan, tanpa async runtime, dan build sekitar tiga menit. Buka dengan `DuckdbDriver::open(path)` atau `DuckdbDriver::open_in_memory()`.
- **[SQL Server](/guide/drivers/official/mssql)**, crate `kiseri-mssql`. Dibangun di atas `tiberius` dengan pool sendiri, diuji di SQL Server 2022 dan 2025, di tokio. TLS-nya membangun library C. Buka dengan `MssqlDriver::connect(url)` atau `MssqlDriver::builder(url)`.

## Perbedaannya {#how-they-differ}

Setiap driver menjalankan conformance suite yang sama, jadi query, transaksi, stream, pembatalan, dan migration berperilaku sama kecuali yang disebut di daftar ini. Setiap perbedaan disengaja, dan [Membuat driver sendiri](/guide/drivers/building/testing) menunjukkan bagaimana suite mencatatnya.

- **Async runtime.** SQLite, Turso, dan DuckDB tidak butuh runtime: koneksinya hidup di thread sendiri, dan executor apa pun bisa dipakai. Postgres berjalan di `Runtime` pilihanmu: tokio (feature default), smol, atau buatanmu sendiri. libSQL, MySQL, MariaDB, dan SQL Server hanya berjalan di tokio.
- **Koneksi.** SQLite, Turso, dan DuckDB punya satu koneksi yang dipakai bersama semua pemanggil, dan menunggu `acquire_timeout` (5 detik) sebelum `Error::ConnectionBusy`. Postgres punya pool, dua per CPU logis secara default, dan menunggu `wait_timeout` (5 detik). libSQL punya pool 4 koneksi dan juga menunggu `wait_timeout` (5 detik). MySQL dan SQL Server punya pool, dua per CPU logis secara default, dan menunggu `wait_timeout` (5 detik) juga.
- **TLS.** Postgres menerima connector pilihanmu lewat feature `tls`, atau membawa connector untuk Neon dengan feature `neon`, dan libSQL menerimanya lewat `with_database`. MySQL dan MariaDB membawa TLS sendiri di balik feature `tls` milik `kiseri-mysql`, dan URL yang memintanya (`require_ssl=true`). SQL Server selalu menyalakannya: `encrypt` dan `trust_server_certificate` di URL yang mengaturnya. SQLite, Turso, dan DuckDB membuka file, jadi tidak menerimanya. Client sync Turso membawa TLS sendiri.
- **Transaksi.** Postgres, MySQL, dan MariaDB menerapkan isolation level dan access mode; SQL Server menerapkan level dan mengabaikan mode, dan DDL-nya ikut di-rollback bersama transaksi; SQLite, Turso, dan libSQL mengabaikannya. MySQL dan MariaDB meng-commit statement DDL seketika, jadi perubahan schema tidak bisa di-rollback. DuckDB tidak punya isolation level dan savepoint, jadi transaksi yang memintanya gagal sebelum ada SQL yang dikirim. Statement yang gagal membatalkan transaksi DuckDB, dan `commit` mengembalikan `Error::TransactionAborted`.
- **`insert_id`.** SQLite, Turso, dan libSQL melaporkan row id terakhir yang di-insert. DuckDB tidak melaporkannya: pakai `returning`. MySQL dan MariaDB melaporkan id pertama dari insert multi-row. SQL Server tidak melaporkannya: pakai `returning`, yang ia tulis sebagai `output`. Postgres tidak, jadi pakai `returning`; MySQL juga tidak punya `returning`, sedangkan MariaDB punya untuk insert dan delete.
- **Query yang di-drop.** Di SQLite, `CancelQuery` dan `KillSession` menghentikan statement, sedangkan `IgnoreQuery` membiarkannya selesai. Turso dan DuckDB sama, dengan `interrupt` milik DuckDB. Di libSQL, query yang di-drop membuang koneksinya dan server menghentikan statement, jadi `IgnoreQuery` tidak bisa membiarkannya selesai. Postgres menjalankan `pg_cancel_backend` atau `pg_terminate_backend` di koneksi kedua dari pool, atau mengirim cancel request di belakang transaction pooler, dan MySQL serta MariaDB menjalankan `KILL QUERY` atau `KILL` dari koneksi kedua. SQL Server tidak punya `KILL QUERY`, jadi `CancelQuery` dan `KillSession` sama-sama menjalankan `KILL` pada session dari koneksi kedua dan menutup koneksi yang dibatalkan.
- **Nilai `json`, `uuid`, dan `jiff`.** SQLite menyimpannya sebagai teks, atau blob 16 byte untuk UUID, lalu mem-parse-nya saat dibaca. Postgres mem-bind dan men-decode type kolom aslinya. MySQL mem-bind JSON dan UUID sebagai teks, dan men-decode kolom `json` serta kolom tanggal dan waktu ke varian `Value`-nya. SQL Server mem-bind UUID sebagai `uniqueidentifier`, menyimpan JSON sebagai teks, dan men-decode kolom tanggal dan waktu ke varian `Value`-nya. Kolom `json` di MariaDB adalah `longtext`, jadi di-decode menjadi teks. DuckDB mem-bind JSON dan UUID sebagai teks, dan membaca kolom `json` dan `uuid` sebagai teks yang di-parse oleh `get`; tanggal dan waktu butuh `jiff` di kedua arah.
- **Kode error.** SQLite melaporkan extended result code, Postgres melaporkan SQLSTATE, dan MySQL, MariaDB, serta SQL Server melaporkan nomor error. Turso, libSQL, dan DuckDB tidak melaporkan kode, dan kind kegagalan constraint dibaca dari pesan.

## Direncanakan {#planned}

| Rilis | Database |
| --- | --- |
| v0.9.0 | [ClickHouse](/guide/drivers/official/clickhouse) |
