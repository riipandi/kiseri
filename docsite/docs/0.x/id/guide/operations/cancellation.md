---
title: Pembatalan
description: Apa yang terjadi pada query yang sedang berjalan ketika future atau stream-nya di-drop, dan cara memilih CancelStrategy.
---

# Pembatalan

Di Rust, men-drop sebuah future adalah cara membatalkannya: `tokio::time::timeout` yang habis, cabang `select!` yang kalah, atau klien yang memutus koneksi dari servermu, semuanya men-drop future dari query yang sedang berjalan. Database tidak tahu soal itu. Kalau dibiarkan, ia terus mengerjakan query yang tidak ditunggu siapa pun, dan koneksi kembali ke pool dalam keadaan yang tidak diketahui.

`CancelStrategy` menentukan apa yang dilakukan Kiseri. Ia berlaku ketika future dari method execute, atau sebuah [stream](/guide/running-queries/streams), di-drop sebelum query selesai.

| Strategi | Yang dilakukan |
| --- | --- |
| `CancelQuery` (default) | Meminta database menghentikan query: `pg_cancel_backend` di Postgres, `KILL QUERY` di MySQL, `KILL` di SQL Server (ia tidak punya `KILL QUERY`), `sqlite3_interrupt` di SQLite dan `interrupt` di DuckDB, `kill query` di ClickHouse. Koneksi dipertahankan. Pembatalan bersifat upaya terbaik, jadi sebuah write masih bisa ter-commit |
| `KillSession` | Mengakhiri sesi database tempat query berjalan, beserta transaksi dan lock-nya: `pg_terminate_backend` di Postgres, `KILL` di MySQL dan SQL Server. Koneksi tidak kembali ke pool. SQLite, DuckDB, dan ClickHouse tidak punya sesi yang bisa dimatikan, jadi perilakunya sama dengan `CancelQuery` |
| `IgnoreQuery` | Berhenti menunggu dan membiarkan query selesai di server. Koneksi tidak dipakai ulang sampai query itu selesai |

## Memilih strategi

Atur default untuk setiap query di sebuah instance lewat dialect, dan timpa untuk satu query dengan `cancel_strategy` di builder:

```rust
use kiseri_postgres::PostgresDialect;
use kiseri::{CancelStrategy, Kiseri};
use kiseri_postgres::PostgresDriver;

let driver = PostgresDriver::connect("postgres://hermione:crookshanks@db.example.com:5432/hogwarts")?;
let db = Kiseri::new(PostgresDialect::new(driver).cancel_strategy(CancelStrategy::KillSession));

let query = db
    .select_from("house")
    .select(["name"])
    .cancel_strategy(CancelStrategy::IgnoreQuery);
```

`kiseri_sqlite::SqliteDialect`, `kiseri_duckdb::DuckdbDialect`, `kiseri_mysql::MysqlDialect`, `kiseri_mysql::MariadbDialect`, dan `kiseri_mysql::AnyMysqlDialect` punya method `cancel_strategy` yang sama.

## Postgres {#postgres}

Snippet membuat tabelnya dengan `run_statement`, helper dari [Schema untuk dijalankan](/guide/running-queries#a-schema-to-run-against). Timeout adalah cara umum untuk membatalkan. Query ini tidur selama tiga puluh detik di server. Timeout men-drop future-nya setelah 300 milidetik, dan `CancelQuery` menghentikan query di server:

```rust
use std::time::Duration;

use kiseri_postgres::PostgresDialect;
use kiseri::{CancelStrategy, Kiseri, sql};
use kiseri_postgres::PostgresDriver;

let driver = PostgresDriver::connect("postgres://hermione:crookshanks@db.example.com:5432/hogwarts")?;
run_statement(&driver, "create table house (id int4 primary key, name text not null)").await?;
let db = Kiseri::new(PostgresDialect::new(driver));

let slow = db
    .select_from("house")
    .select(["name"])
    .and_where("id", ">", sql::raw("(select 0 from pg_sleep(30))"))
    .cancel_strategy(CancelStrategy::CancelQuery);

let outcome = tokio::time::timeout(Duration::from_millis(300), slow.execute()).await;
println!("timed out: {}", outcome.is_err());

let houses = db.select_from("house").select(["name"]).execute().await?;
println!("the next query ran: {} houses", houses.len());
```

```text
timed out: true
the next query ran: 0 houses
```

Di server lokal, query yang dibatalkan hilang dari `pg_stat_activity` sesaat setelah timeout. Pemeriksaan yang sama dengan `IgnoreQuery` menunjukkan query masih berjalan sampai tidurnya selesai, dan dengan `KillSession` menunjukkan sesinya hilang.

Cara Postgres menjalankan tiap strategi:

- `CancelQuery` dan `KillSession` menjalankan panggilan `pg_*` mereka di koneksi kedua dari pool yang sama. Panggilan sudah terkirim ketika ia kembali, dan koneksi yang dibatalkan ditahan sampai querinya selesai, jadi pembatalan yang terlambat tidak bisa mengenai query milik pemanggil berikutnya.
- Ketika pool penuh dan tidak punya koneksi yang menganggur, tidak ada koneksi kedua yang bisa dipakai: selalu begitu pada pool berisi satu, dan setiap kali semua koneksi sedang sibuk. Driver lalu mengirim cancel request dengan cara `tokio-postgres`, yang membuka koneksinya sendiri dan tidak mendapat konfirmasi. Koneksi itu memakai TLS connector yang kamu berikan ke builder, dan **tanpa TLS** kalau kamu tidak memberikannya. Karena tidak bisa tahu kapan pembatalan berlaku, koneksinya ditutup alih-alih dipakai ulang. Sisakan satu koneksi cadangan di pool (`max_size` di atas jumlah query yang berjalan bersamaan) kalau itu penting bagimu.
- Di belakang [transaction pooler](/guide/drivers/official/postgres#transaction-pooler), driver selalu mengirim cancel request itu, juga untuk `KillSession`, lalu menutup koneksinya. Atur `transaction_pooler(true)` untuk server seperti itu: tanpanya, pembatalan bisa mengenai query client lain.
- Process id backend yang dibutuhkan panggilan itu dibaca sekali per koneksi, sebelum query pertama yang mungkin memerlukannya.
- Query yang dibatalkan server, siapa pun yang memintanya, mengembalikan `Error::Cancelled` ke pemanggil yang masih menunggu.

## MySQL {#mysql}

Bagian ini berlaku juga untuk MariaDB: keduanya memakai satu driver.

`mysql_async` tidak aman dibatalkan: future query yang di-drop membuat koneksi tertinggal satu jawaban. Karena itu driver MySQL menjalankan setiap statement di task pada runtime tokio tempat driver dibangun, yang memegang koneksinya, dan future yang di-drop membiarkan task itu berjalan sementara task pembersih mengikuti strategi:

- `CancelQuery` mengirim `KILL QUERY <thread id>` dari koneksi kedua, yang diambil dari pool atau dibuka khusus untuk itu ketika pool penuh, dan menunggu statement berakhir. Koneksi lalu di-reset dan kembali ke pool.
- `KillSession` mengirim `KILL` dan menutup koneksi.
- `IgnoreQuery` menunggu statement selesai, lalu me-reset koneksi.
- Reset mengakhiri transaksi, dan melepas lock `get_lock` serta tabel sementara. Kalau `KILL` tidak bisa dikirim, atau pembersihan butuh lebih dari 30 detik, koneksi ditutup.
- Statement yang dihentikan server adalah `Error::Cancelled` bagi pemanggil yang masih menunggu, siapa pun yang memintanya.

## SQL Server {#sql-server}

`tiberius` tidak aman dibatalkan, dan tidak bisa membatalkan statement setelah future-nya di-drop. Jadi driver SQL Server menjalankan setiap statement di task runtime tokio yang memegang koneksinya, seperti driver MySQL, dan future yang di-drop meninggalkan task itu sementara pembersihan mengikuti strategi:

- `CancelQuery` dan `KillSession` sama-sama mengirim `KILL <session id>` dari koneksi kedua dan menutup koneksi yang dibatalkan. SQL Server tidak punya `KILL QUERY`, dan tidak bisa menghentikan satu statement sambil mempertahankan session-nya, jadi `CancelQuery` tidak mempertahankan koneksi seperti di tempat lain. Server me-rollback transaksi terbuka milik session itu.
- `IgnoreQuery` menunggu statement berakhir, me-rollback transaksi yang terbuka, mengembalikan isolation level ke read committed, dan mengembalikan koneksi ke pool.
- `KILL` butuh izin `ALTER ANY CONNECTION`, yang dimiliki anggota `sysadmin` dan `processadmin`. Tanpa izin itu `KILL` gagal, koneksi tetap ditutup, dan server menghentikan statement saat ia berikutnya menulis ke socket yang tertutup.
- Statement yang dihentikan server (error 596) adalah `Error::Cancelled` bagi pemanggil yang masih menunggu, siapa pun yang memintanya.

## ClickHouse {#clickhouse}

Setiap statement adalah request HTTP dengan id sendiri, dan tidak ada session yang perlu dipertahankan. `CancelQuery` dan `KillSession` sama-sama menutup request dan mengirim `kill query` untuk id itu. `IgnoreQuery` membiarkan statement selesai. `update` yang sudah mulai adalah mutation, yang diselesaikan server sendiri apa pun pilihanmu.

## SQLite

SQLite punya satu koneksi, jadi query yang dibatalkan membuat semua yang lain menunggu sampai ia selesai ditangani. `CancelQuery` dan `KillSession` memanggil `InterruptHandle::interrupt` sampai worker thread selesai dengan statement itu, dan menjaga koneksi tetap sibuk selama itu. `IgnoreQuery` membiarkan statement selesai. SQLite me-rollback write yang terinterupsi, dan seluruh transaksi kalau write itu berjalan di dalam salah satunya.

## DuckDB

DuckDB bekerja seperti SQLite: satu koneksi, jadi query yang dibatalkan membuat semua yang lain menunggu sampai ia selesai ditangani. `CancelQuery` dan `KillSession` memanggil `interrupt` milik DuckDB sampai worker thread selesai dengan statement itu, dan menjaga koneksi tetap sibuk selama itu. `IgnoreQuery` membiarkan statement selesai. Interrupt di dalam transaksi membatalkan transaksinya, seperti error apa pun di DuckDB: lihat [transaksi DuckDB](/guide/drivers/official/duckdb#transactions).

## Membatalkan di dalam transaksi

Future query yang di-drop di tengah [transaksi](/guide/transactions/dropped) membatalkan (abort) transaksi itu, apa pun strateginya. Koneksi ikut hilang bersama query, karena tidak ada yang tahu keadaan transaksinya. Query berikutnya di koneksi itu mengembalikan `Error::TransactionAborted`.

## Stream {#streams}

Men-drop stream sebelum row terakhir membatalkan query dengan cara yang sama. Stream menahan koneksinya sampai selesai atau di-drop, jadi men-drop-nya juga cara untuk mengembalikan koneksi:

```rust
use futures_util::StreamExt;

db.insert_into("house").values([("id", 1.into()), ("name", "Gryffindor".into())]).execute_result().await?;
let mut names = db.select_from("house").select(["name"]).stream(100);
let first = names.next().await;
println!("got a row: {}", first.is_some());
drop(names);
println!("{} house after the drop", db.select_from("house").select_all().execute().await?.len());
```

```text
got a row: true
1 house after the drop
```
