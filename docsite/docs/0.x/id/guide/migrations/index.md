---
title: Migration
description: Apa itu migration di Kiseri, bagaimana file migration diberi nama dan diurutkan, serta halaman mana yang membahas cara menulisnya dan mana yang membahas cara menjalankannya.
---

# Migration

:::warning Belum dirilis
Migration sudah berjalan di repositori untuk SQLite dan Postgres. Belum ada yang dirilis: crate di crates.io (0.0.0) belum punya API, jadi kamu perlu [checkout lokal](/guide/installation#try-the-library). Nama dan signature bisa berubah sebelum v0.1.0. [Perintah `kiseri`](/guide/cli) menjalankan migration yang sama dari terminal, dan kodemu sendiri bisa menjalankannya dengan `Migrator`.
:::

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

Setiap migration berjalan di transaksinya sendiri, dan row yang mencatatnya ditulis di transaksi yang sama. Migration yang gagal tidak meninggalkan perubahan maupun row, dan migration sebelumnya tetap utuh. Ini berlaku di SQLite dan Postgres, yang sama-sama me-rollback DDL.

Statement yang ditolak Postgres di dalam transaksi punya marker sendiri: lihat [Statement yang tidak bisa berjalan dalam transaksi](/guide/migrations/sql#statements-that-cannot-run-in-a-transaction). Migration Rust melakukan hal yang sama dengan `pub const TRANSACTION: bool = false;`.

## Selanjutnya

- [Perintah `kiseri`](/guide/cli) menjalankan, me-rollback, dan memeriksa migration dari terminal.
- [Schema builder](/guide/schema) adalah yang dipanggil sebuah migration Rust.
- [Transaksi](/guide/transactions) menjelaskan koneksi pin yang dipakai sebuah run.
