---
title: Perintah database
description: "Buat, drop, dan reset database dengan database:create, database:drop, dan database:reset, serta konfirmasi yang menjaga server jarak jauh."
---

# Perintah database

## database:create {#databasecreate}

`kiseri database:create` membuat database yang disebut URL.

Di Postgres ia terhubung ke database `postgres` di server yang sama dan menjalankan `create database`, dengan nama dikutip sebagai identifier. Ia gagal dengan pesan server kalau database sudah ada. Di MySQL ia terhubung ke server yang sama tanpa database di URL, dengan kredensial, host, port, dan query yang sama, lalu menjalankan `create database`, dengan nama dikutip sebagai identifier; ia gagal dengan pesan server kalau database sudah ada. Di SQL Server ia terhubung ke database `master` di server yang sama, jadi login yang database default-nya adalah database yang sedang kamu buat tetap bisa terhubung, lalu menjalankan `create database`; ia gagal dengan pesan server kalau database sudah ada. Di ClickHouse ia terhubung ke database `system` di server yang sama dan melakukan hal yang sama. Di SQLite ia membuat file beserta folder yang belum ada, dan gagal kalau filenya sudah ada. DuckDB sama, hanya saja perintahnya membuka file lewat driver, karena file kosong bukan database DuckDB:

```text
created database /home/harry/hogwarts/hogwarts.db
```

## database:drop {#databasedrop}

`kiseri database:drop [--force]` men-drop database. Di Postgres ia memeriksa `pg_database` lewat database `postgres`, lalu menjalankan `drop database if exists`, jadi database yang sudah hilang bukan error: ia mencetak `nothing to drop: database <name> does not exist`. Server menolak selama sesi lain masih terhubung ke database itu. Ia menolak men-drop `postgres` itu sendiri. Di MySQL ia memeriksa `information_schema.schemata`, lalu menjalankan `drop database if exists`, dan menolak `mysql`, `information_schema`, `performance_schema`, dan `sys`, huruf besar atau kecil. Di SQL Server ia menolak `master`, `model`, `msdb`, dan `tempdb`, mencetak `nothing to drop` untuk nama yang tidak ada di `sys.databases`, lalu mengakhiri setiap sesi lain dengan `alter database .. set single_user with rollback immediate` dan menjalankan `drop database if exists`. Drop yang gagal sesudah itu meninggalkan database dalam mode single-user, dan `database:drop` berikutnya membersihkannya. Di ClickHouse ia menolak `default`, `system`, dan `information_schema`, huruf besar atau kecil, mencetak `nothing to drop` untuk nama yang tidak ada di `system.databases`, lalu menjalankan `drop database if exists .. sync`, yang menunggu sampai datanya hilang. Di DuckDB ia menghapus file beserta `.wal`-nya, setelah membaca magic `DUCK` di header file, dan membiarkan direktori `<file>.tmp` tempat DuckDB menumpahkan sort dan join besar: hapus sendiri. Di SQLite ia menghapus file beserta file `-wal`, `-shm`, dan `-journal`-nya, dan mencetak `nothing to drop: <path> does not exist` kalau tidak ada satu pun. Ia memeriksa file lebih dulu: file yang tidak diawali header SQLite (file kosong, yang ditulis `database:create`, tidak masalah) adalah error dan tidak ada yang dihapus, jadi path yang salah tidak pernah menghapus file milik orang lain. Ia meminta [konfirmasi](#the-confirmation-on-destructive-commands) ketika database bukan lokal.

```text
dropped database /home/harry/hogwarts/hogwarts.db
```

`database:create` dan `database:drop` sama-sama menolak `sqlite::memory:`, `turso::memory:`, dan `duckdb::memory:`, yang hanya hidup di dalam satu process yang berjalan. File Turso bekerja seperti file SQLite, dan `database:drop` juga menghapus file `-log`-nya. Ketiga perintah menolak URL libSQL sebelum bertanya atau terhubung, karena server membuat dan menghapus database-nya sendiri: pakai `turso db create` dan `turso db destroy` di Turso Cloud, atau panggilan namespace di API admin `sqld`.

## database:reset {#databasereset}

`kiseri database:reset [--force]` adalah `database:drop`, `database:create`, dan `migration:run` dalam satu perintah, dengan konfirmasi yang sama seperti `database:drop`.

## Konfirmasi pada perintah destruktif {#the-confirmation-on-destructive-commands}

`migration:reset`, `migration:fresh`, `database:drop`, dan `database:reset` berhenti dan bertanya sebelum berjalan terhadap server Postgres, MySQL, MariaDB, SQL Server, ClickHouse, atau libSQL jarak jauh. Database dianggap lokal, dan tidak butuh konfirmasi, kalau ia file SQLite, Turso, atau DuckDB atau database in-memory, URL libSQL yang host-nya `localhost`, nama di bawah `.localhost` (seperti `hogwarts.localhost`, bentuk yang dibaca `sqld` untuk namespace), atau alamat loopback, atau URL Postgres yang hanya bisa menjangkau mesin ini: setiap host (di URL dan di parameter `host=` apa pun) adalah `localhost`, alamat di `127.0.0.0/8`, `::1`, direktori Unix socket, atau tidak ada, dan setiap `hostaddr=` adalah alamat loopback. URL MySQL, MariaDB, SQL Server, atau ClickHouse lokal hanya kalau host-nya `localhost` atau alamat loopback sebagaimana tertulis: `127.1`, host yang di-percent-encode, dan URL tanpa host dianggap jarak jauh. `kiseri` membaca URL seperti driver membacanya, dan URL yang tidak bisa ia baca dengan cara yang sama (`@` setelah kredensial, host yang cacat) dianggap jarak jauh.

Terhadap host lain, perintah mencetak host dan database lalu menunggumu mengetik nama database (untuk server libSQL, host-nya). Nama yang tidak cocok tidak mengubah apa pun:

```text
About to drop the database `hogwarts` on db.example.com.
Type the database name to continue: azkaban
error: the name did not match; nothing was changed
```

`--force` melewati pertanyaan itu. Tanpa terminal di stdin, seperti di skrip atau CI, perintah tidak bisa bertanya, jadi ia gagal sebelum terhubung kecuali kamu memberi `--force`:

```text
error: refusing to drop the database on db.example.com without --force: the database is not local and there is no terminal to confirm on
```

Pemeriksaan membaca URL dan tidak pernah passwordnya. `migration:rollback`, `migration:run`, `seed:run`, dan `sql` tidak dijaga.
