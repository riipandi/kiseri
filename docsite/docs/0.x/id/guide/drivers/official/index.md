---
title: Driver resmi
description: "Driver yang disertakan Kiseri, SQLite dan Postgres, berdampingan: koneksi, runtime, TLS, pembatalan, dan cara nilai disimpan."
---

# Driver resmi

Setiap driver resmi adalah crate yang memuat dialect sebuah database beserta drivernya. Driver berada di balik feature Cargo default `driver`, jadi `default-features = false` menyisakan dialect saja (lihat [pemakaian compile-only](/guide/drivers#compile-only-use-without-the-driver)). Tabel ini menyandingkan dua driver yang sudah berjalan; masing-masing punya halamannya sendiri.

| | [SQLite](/guide/drivers/official/sqlite) | [Postgres](/guide/drivers/official/postgres) |
| --- | --- | --- |
| Crate | `kiseri-sqlite` | `kiseri-postgres` |
| Dibangun di atas | `rusqlite`, dengan SQLite yang dibundel | `tokio-postgres`, dengan pool sendiri |
| Status | Jalan | Jalan |
| Versi database | SQLite 3.55.0 yang dibundel, satu-satunya yang diuji ([detail](/guide/drivers/official/sqlite#supported-versions)) | Postgres 17 atau lebih baru, diuji di 17, 18, dan 19 ([detail](/guide/drivers/official/postgres#supported-versions)) |
| Cara membukanya | `SqliteDriver::open(path)` atau `SqliteDriver::in_memory()` | `PostgresDriver::connect(url)` atau `PostgresDriver::builder(url)` |
| Runtime async | Tidak perlu: koneksi hidup di thread sendiri, dan executor apa pun bisa dipakai | Kamu memilih `Runtime`: tokio (feature default), smol, atau buatanmu sendiri |
| Koneksi | Satu, dipakai bersama oleh semua pemanggil | Sebuah pool, empat per CPU secara default |
| Saat sibuk | `acquire_timeout`, default 5 detik, lalu `Error::ConnectionBusy` | `wait_timeout`, default 5 detik, lalu `Error::ConnectionBusy` |
| TLS | Tidak berlaku: membuka file | Feature `tls` dan connector pilihanmu |
| Isolation level dan access mode | Diabaikan | Diterapkan pada transaksi |
| `insert_id` dari sebuah write | Row id terakhir yang disisipkan | Tidak dilaporkan: pakai `returning` |
| Query yang di-drop | `CancelQuery` dan `KillSession` menginterupsi statement; `IgnoreQuery` membiarkannya selesai | `pg_cancel_backend` atau `pg_terminate_backend` pada koneksi pool kedua |
| Nilai `json`, `uuid`, `jiff` | Disimpan sebagai teks, atau blob 16 byte untuk UUID, dan di-parse saat dibaca | Di-bind ke dan di-decode dari tipe kolom native |
| Kode error | Extended result code | SQLSTATE |

Kedua driver menjalankan conformance suite yang sama, jadi query, transaksi, stream, pembatalan, dan migration berperilaku sama di mana pun tabel tidak menyebut perbedaan. Setiap perbedaan di dalamnya disengaja, dan [Membuat driver sendiri](/guide/drivers/building/testing) menunjukkan bagaimana suite mencatatnya.

Turso dan libSQL [direncanakan untuk v0.2.0](/guide/drivers/official/turso).
