---
title: Roadmap
description: Urutan pembangunan Kiseri, langkah mana yang sudah masuk repositori, dan apa yang direncanakan berikutnya.
---

# Roadmap

Urutannya adalah urutan pengerjaan, dan setiap langkah dibangun di atas langkah sebelumnya. Langkah 1 sampai 6 dirilis di v0.1.0, rilis pertama. Langkah 7 dirilis di v0.2.0, langkah 8 dirilis di v0.3.0, langkah 9 dirilis di v0.4.0, langkah 10 dirilis di v0.6.0, langkah 11 dirilis di v0.7.0, langkah 12 dirilis di v0.8.0, dan langkah 13 dirilis di v0.9.0.

1. **Query tree dan compiler SQL.** Selesai di v0.1.0. Tree yang dihasilkan setiap builder, dan compiler untuk SQLite dan Postgres (masing-masing di crate drivernya), diuji terhadap kumpulan SQL yang diharapkan untuk tiap dialect. Lihat [query builder](/guide/query-builder).
2. **Menjalankan query.** Selesai di v0.1.0. Driver untuk SQLite dan Postgres, row dan `#[derive(FromRow)]`, transaksi dengan savepoint, stream, dan pembatalan query. Lihat [menjalankan query](/guide/running-queries), [transaksi](/guide/transactions), [driver](/guide/drivers), [error](/guide/operations/errors), dan [pembatalan](/guide/operations/cancellation).
3. **Schema builder dan migration.** Selesai di v0.1.0. Buat, ubah, dan drop tabel serta index dari Rust, baca tabel dan kolom database, dan jalankan migration dari file SQL atau dari kode Rust, dalam batch dengan checksum dan lock di Postgres. Lihat [schema builder](/guide/schema) dan [migration](/guide/migrations).
4. **Perintah `kiseri`.** Selesai di v0.1.0. Migration, seed, database, dan query sekali jalan dari terminal, dikonfigurasi lewat `kiseri.toml` dan environment, dengan migration Rust dan seed Rust yang dijalankan lewat binary-mu sendiri. Lihat [perintah `kiseri`](/guide/cli). Belum ada di dalamnya: TLS ke libSQL.
5. **Permukaan query yang lebih luas.** Selesai di v0.1.0. Join dengan beberapa kondisi dan lateral join, function, aggregate, window function dan `case`, set operation, common table expression, `on_conflict`, JSON path dan helper, `merge_into` di Postgres, dan [plugin](/guide/plugins) (`WithSchema`, `CamelCase`, `ParseJsonResults`, `DeduplicateJoins`). Lihat [query builder](/guide/query-builder) dan [batasan](/guide/limitations).
6. **Lapisan bertype yang opsional.** Selesai di v0.1.0. `#[derive(Table)]` memberi handle tabel dan kolom yang memeriksa type nilai filter dan join, struct `New` dan `Patch` untuk insert dan update, dan `kiseri schema:generate` menulis struct dari databasemu. Query builder tanpa type tetap lengkap dengan sendirinya. Lihat [typed query](/guide/typed-queries) dan [perintah schema](/guide/cli/schema).
7. **Turso dan libSQL.** Selesai di v0.2.0. `kiseri-turso` menjalankan database Turso embedded, dengan enkripsi, MVCC, dan sinkronisasi dengan Turso Cloud. `kiseri-libsql` menjalankan database libSQL jarak jauh lewat HTTP, dengan pool sendiri dan kunci migration. Perintah `kiseri` menjangkau keduanya. Lihat [driver Turso](/guide/drivers/official/turso), [driver libSQL](/guide/drivers/official/libsql), dan [perintah `kiseri`](/guide/cli).
8. **MySQL.** Selesai di v0.3.0. `kiseri-mysql` menjalankan Kiseri di MySQL 8.4 dan yang lebih baru, di atas `mysql_async` dengan pool sendiri dan TLS opsional, dan migrator mengambil lock dengan `get_lock`. Query builder mendapat apa yang hanya dijalankan MySQL: `ignore` dan `on_duplicate_key_update` pada insert, `order_by` dan `limit` pada update dan delete, `modify_column` dan `add_index` pada `alter_table`, serta `unsigned`. Perintah `kiseri` menjangkau MySQL, termasuk lewat TLS. Lihat [driver MySQL](/guide/drivers/official/mysql) dan [perintah `kiseri`](/guide/cli).
9. **MariaDB.** Selesai di v0.4.0. `MariadbDialect` di `kiseri-mysql` menjalankan Kiseri di MariaDB 10.11 dan yang lebih baru, di atas driver dan pool yang sama dengan MySQL, dengan `returning` pada insert dan delete serta `if not exists` pada `create index`. `kiseri_mysql::connect` membaca flavor servernya dan mengembalikan dialect yang cocok. Compiler menolak apa yang tidak bisa dijalankan MariaDB: lateral join, operator JSON `->` dan `->>`, `for share`, dan `returning` pada update. Perintah `kiseri` menjangkau MariaDB, membaca flavor dari server, dan kini berbicara TLS ke Postgres. `Context::connect` menjadi async. Lihat [driver MariaDB](/guide/drivers/official/mariadb) dan [perintah `kiseri`](/guide/cli).
10. **DuckDB.** Selesai di v0.6.0. `kiseri-duckdb` menjalankan Kiseri di DuckDB 2.0, database analitik embedded, di atas crate resmi `duckdb` dengan engine bawaan, satu koneksi di thread sendiri, dan tanpa async runtime. Compiler menolak apa yang tidak bisa dijalankan DuckDB: kolom auto-increment dan identity (key datang dari sequence), generated column yang stored, foreign-key action yang mengubah baris, `insert or abort`, dan row lock, dan transaksi yang meminta savepoint atau isolation level gagal sebelum ada SQL. Statement yang gagal membatalkan transaksi DuckDB, dan `commit` mengembalikan `TransactionAborted`. Perintah `kiseri` menjangkau DuckDB lewat feature `duckdb` yang opt-in, yang dilewatkan build rilis. Lihat [driver DuckDB](/guide/drivers/official/duckdb) dan [perintah `kiseri`](/guide/cli).
11. **SQL Server.** Selesai di v0.7.0. `kiseri-mssql` menjalankan Kiseri di SQL Server 2022 dan 2025, di atas `tiberius` dengan pool sendiri, TLS di `rustls`, dan lock migrator yang diambil dengan `sp_getapplock`. `limit` dan `offset` tetap satu API sebagai `offset .. rows fetch next .. rows only`, dan `returning` dikompilasi menjadi `output`, jadi tabel yang punya trigger menolaknya. Compiler menolak apa yang tidak punya sintaks di T-SQL: `on conflict` beserta kerabatnya, row lock, join `lateral`, dan `create table if not exists`. Query yang di-drop dihentikan dengan `KILL` dari koneksi kedua. Perintah `kiseri` menjangkau SQL Server secara default, dan build rilis membawanya. Lihat [driver SQL Server](/guide/drivers/official/mssql) dan [perintah `kiseri`](/guide/cli).
12. **Neon.** Selesai di v0.8.0. `kiseri-postgres` berjalan di endpoint direct dan pooled milik Neon, dan feature opsional `neon` membawa connector TLS serta mengenali keduanya dari host-nya. Driver punya pengaturan untuk pooler Postgres mana pun dalam transaction mode: query yang di-drop berakhir sendirian, query pulih setelah perubahan schema, dan migrator menolak pooler serta meminta koneksi langsung. Lihat [Neon](/guide/drivers/official/neon) dan [Di belakang transaction pooler](/guide/drivers/official/postgres#transaction-pooler).
13. **ClickHouse.** Selesai di v0.9.0. `kiseri-clickhouse` menjalankan Kiseri di ClickHouse 26.3 dan 26.8, di atas client resmi `clickhouse` lewat HTTP. `update` dikompilasi menjadi `alter table .. update`, `insert` mengirim barisnya sebagai data berapa pun jumlahnya, dan driver mengirim setting yang menjaga null tetap null. ClickHouse tidak punya transaksi, jadi memulainya adalah error, dan lock migrator berupa tabel. Compiler menolak apa yang tidak punya sintaks di ClickHouse: `returning`, bentuk upsert, constraint unik, dan foreign key. Perintah `kiseri` menjangkau ClickHouse secara default. Lihat [driver ClickHouse](/guide/drivers/official/clickhouse).

## Dukungan database {#database-support}

v0.1.0 merilis SQLite dan Postgres, v0.2.0 menambah Turso dan libSQL, v0.3.0 menambah MySQL, v0.4.0 menambah MariaDB, v0.6.0 menambah DuckDB, v0.7.0 menambah SQL Server, v0.8.0 menambah Neon, dan v0.9.0 menambah ClickHouse. Belum ada database lain yang dijadwalkan.

| Rilis | Database |
| --- | --- |
| v0.2.0 | Turso, libSQL |
| v0.3.0 | MySQL |
| v0.4.0 | MariaDB |
| v0.6.0 | DuckDB |
| v0.7.0 | SQL Server |
| v0.8.0 | Neon |
| v0.9.0 | ClickHouse |

v0.5.0 tidak menambah database. MySQL dan MariaDB berbagi satu crate, `kiseri-mysql`.

## Belum dijadwalkan {#not-scheduled-yet}

Hal-hal ini belum punya target rilis. Masing-masing menunggu sebuah keputusan, dan tidak ada yang dijanjikan untuk rilis tertentu.

- **View, schema, tipe kustom, dan komentar di schema builder.** Builder mencakup tabel dan index. Sampai builder-nya bertambah, jalankan SQL itu sebagai [statement raw](/guide/query-builder/raw-sql#run-a-statement), atau tulis di file [migration SQL](/guide/migrations/sql), yang mengirim setiap statement apa adanya.
- **TLS ke libSQL di perintah `kiseri`.** Feature `tls` milik library sudah berfungsi untuk Postgres ([driver Postgres](/guide/drivers/official/postgres#tls)), begitu pula konektor TLS untuk libSQL ([driver libSQL](/guide/drivers/official/libsql#tls-and-turso-cloud)). Perintahnya menolak URL `libsql://` dan `https://`, karena konektor TLS yang cocok dengan `libsql` membawa advisory keamanan yang sudah diketahui. Ini menunggu `libsql` pindah ke `hyper` 1. Untuk server jarak jauh, pakai SSH tunnel atau jaringan privat.
- **Lebih banyak tipe nilai Postgres.** `numeric` saat ini dibaca sebagai teks. Array, `interval`, dan `inet` gagal di-decode: cast kolomnya ke `text` di query, atau jangan sertakan. Lihat [Men-decode nilai](/guide/drivers/official/postgres#decoding-values).

Ikuti perkembangannya di [repositori](https://github.com/riipandi/kiseri) dan [catatan rilis](/releases).
