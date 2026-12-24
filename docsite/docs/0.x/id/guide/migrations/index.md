---
title: Migration
description: Apa itu migration di Kiseri, bagaimana file migration diberi nama dan diurutkan, serta halaman mana yang membahas cara menulisnya dan mana yang membahas cara menjalankannya.
---

# Migration

[Perintah `kiseri`](/guide/cli) menjalankan migration yang sama dari terminal, dan kodemu sendiri bisa menjalankannya dengan `Migrator`.

Migration adalah perubahan pada database yang disimpan dalam sebuah file dan dijalankan satu kali. Kiseri menerima migration berupa file SQL atau fungsi Rust, menerapkan yang baru secara berurutan, dan mencatat masing-masing di sebuah tabel, sehingga database selalu tahu migration mana yang sudah dimilikinya. Bagian ini dibagi menurut apa yang sedang kamu kerjakan.

| Halaman | Baca ini kalau |
| --- | --- |
| [Migration SQL](/guide/migrations/sql) | Kamu menulis migration sebagai file SQL: marker, statement, dan cara keluar dari transaksi |
| [Migration Rust](/guide/migrations/rust) | Sebuah migration butuh kode, atau kamu ingin menanam folder ke binary dengan `migrations!` |
| [Menjalankan migration](/guide/migrations/running) | Kamu menerapkan, me-rollback, atau memeriksa migration, dari perintah `kiseri` atau dari kodemu, dan ingin tahu soal pengecekan, error, dan tabel migration |

## Nama dan urutan {#name-and-order}

File migration bernama `<version>_<name>.sql` atau `<version>_<name>.rs`. Version adalah angka sebelum `_` pertama, bilangan bulat minimal 1. Migration dijalankan menurut urutan numerik version-nya, bukan urutan alfabet namanya.

```text
migrations/
  00000001_create_house_table.sql
  00000002_create_wizard_table.sql
  00000003_sort_the_first_years.rs
```

Dua gaya bisa dipakai, dan satu set memakai salah satunya. Urutan berjalan memakai delapan digit (`00000001`), dan timestamp memakai UTC `YYYYMMDDHHMMSS` (`20261213120000_add_wand_column.sql`). File diurutkan menurut angkanya. Set yang memuat nomor urut sekaligus timestamp adalah error yang menyebut satu file dari masing-masing jenis: file timestamp yang dibuat di sebuah branch kalau tidak akan terurut di sekitar nomor urut. `kiseri migration:fix` menomori ulang file timestamp ke dalam urutan berjalan. Dua file dengan version yang sama adalah error yang menyebut keduanya.

Nama tanpa ekstensinya (`00000001_create_house_table`) adalah yang dicatat database.

## Transaksi

Setiap migration berjalan di transaksinya sendiri, dan row yang mencatatnya ditulis di transaksi yang sama. Migration yang gagal tidak meninggalkan perubahan maupun row, dan migration sebelumnya tetap utuh. Ini berlaku di SQLite, Postgres, SQL Server, dan DuckDB, yang sama-sama me-rollback DDL. Di DuckDB sequence di balik sebuah key adalah objek schema tersendiri, jadi migration yang membuatnya butuh `down` yang menghapusnya: lihat [DuckDB](/guide/drivers/official/duckdb#migrations). MySQL, MariaDB, dan ClickHouse tidak: lihat [Database yang tidak bisa me-rollback DDL](#databases-that-cannot-roll-back-ddl).

Statement yang ditolak Postgres di dalam transaksi punya marker sendiri: lihat [Statement yang tidak bisa berjalan dalam transaksi](/guide/migrations/sql#statements-that-cannot-run-in-a-transaction). Migration Rust melakukan hal yang sama dengan `pub const TRANSACTION: bool = false;`.

## Database yang tidak bisa me-rollback DDL {#databases-that-cannot-roll-back-ddl}

MySQL dan MariaDB meng-commit setiap statement DDL (`create table`, `alter table`, `drop table`, dan lainnya) seketika, dan tidak ada transaksi yang bisa membatalkannya. Jadi migrator menjalankan migration di keduanya tanpa transaksi sama sekali, dan menulis row-nya setelah statement migration selesai dijalankan. Akibatnya ada tiga:

- Migration dengan beberapa statement tidak atomik. Kalau satu gagal, statement sebelumnya tetap berlaku, dan tidak ada row yang ditulis.
- Run berikutnya memulai migration lagi dari statement pertamanya, dan gagal di statement pertama yang sudah pernah berjalan, dengan error seperti `Table 'owl' already exists`.
- Statement data di dalam migration juga tidak di-rollback.

Untuk memulihkan migration yang gagal di tengah jalan:

1. Jalankan `kiseri migration:status`. Migration-nya `pending`, karena belum punya row.
2. Lihat apa yang ditinggalkannya dengan `kiseri sql "show tables"`, lalu batalkan setiap statement yang sudah berjalan: `kiseri sql "drop table owl"`.
3. Perbaiki migration-nya dan jalankan lagi. Checksum-nya belum pernah dicatat, jadi mengedit file diperbolehkan.

Supaya tidak perlu memulihkan, taruh satu statement DDL di setiap migration, dan tulis `create table if not exists` serta `drop table if exists` agar menjalankan migration lagi tidak berbahaya. Bagian `down` yang gagal di tengah jalan punya masalah yang sama, dan row-nya tetap ada.

ClickHouse tidak punya transaksi sama sekali, jadi hal yang sama berlaku di sana. Lock migrasinya berupa tabel yang tertinggal kalau run dimatikan paksa: lihat [ClickHouse](/guide/drivers/official/clickhouse#migrations).

## Selanjutnya

- [Perintah `kiseri`](/guide/cli) menjalankan, me-rollback, dan memeriksa migration dari terminal.
- [Schema builder](/guide/schema) adalah yang dipanggil sebuah migration Rust.
- [Transaksi](/guide/transactions) menjelaskan koneksi pin yang dipakai sebuah run.
