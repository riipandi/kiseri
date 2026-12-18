---
title: Driver libSQL
description: "Jalankan Kiseri di atas database libSQL jarak jauh, baik libsql-server maupun Turso Cloud: pool, timeout, TLS, transaksi, migrasi, dan batas database jarak jauh."
---

# Driver libSQL

`kiseri-libsql` menjalankan Kiseri di atas database libSQL jarak jauh: `libsql-server` (`sqld`) atau database yang di-host di Turso Cloud. Crate ini memakai compiler dan introspector SQLite dari `kiseri-sqlite` tanpa `rusqlite`, dan menambahkan driver untuk client `libsql`. Driver berbicara HTTP, menyimpan pool koneksi terbatas miliknya sendiri, dan berjalan di tokio.

:::warning Rilis di v0.2.0
Crate-nya sudah ada di repositori dan lulus seluruh suite driver, tetapi belum ada di crates.io sampai v0.2.0. Konektor TLS yang kamu butuhkan untuk Turso Cloud kamu bawa sendiri: lihat [TLS dan Turso Cloud](#tls-and-turso-cloud).
:::

## Instalasi

```toml
[dependencies]
kiseri = "0.1"
kiseri-libsql = "0.2"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

`libsql` panik tanpa reactor tokio, jadi setiap panggilan harus berjalan di bawah runtime tokio. `json`, `uuid`, dan `jiff` meneruskan fitur `kiseri` yang bernama sama, dan menyimpan nilainya seperti `kiseri-sqlite`. Crate ini memakai `libsql` hanya untuk akses jarak jauh: mode embedded dan replica-nya membangun salinan C dari SQLite yang tidak bisa di-link dengan `rusqlite` milik `kiseri-sqlite`. Untuk file lokal, pakai [SQLite](/guide/drivers/official/sqlite) atau [Turso](/guide/drivers/official/turso).

## Versi yang didukung {#supported-versions}

`kiseri-libsql` bergantung pada `libsql` di versi persis `0.10.0`, dan hanya diuji pada `libsql-server` yang baru. Versi server tidak dipersyaratkan maupun dicek. Versinya dinyatakan di [tabel versi yang didukung](/guide/limitations#supported-database-versions).

## Menyambung {#connect}

```rust
use kiseri::Kiseri;
use kiseri_libsql::{LibsqlDialect, LibsqlDriver};

let driver = LibsqlDriver::connect("http://127.0.0.1:8080", "").await?;
let db = Kiseri::new(LibsqlDialect::new(driver));
let houses = db.select_from("house").select_all().execute().await?;
```

`connect(url, token)` memakai nilai default. Token boleh kosong untuk server yang tidak memeriksanya. `builder(url)` mengatur token dan pool:

```rust
use std::time::Duration;

let driver = LibsqlDriver::builder("http://127.0.0.1:8080")
    .auth_token(std::env::var("TURSO_AUTH_TOKEN")?)
    .max_size(8)
    .wait_timeout(Duration::from_secs(2))
    .request_timeout(Duration::from_secs(10))
    .build()
    .await?;
```

| Pengaturan | Fungsinya |
| --- | --- |
| `auth_token(token)` | Token yang dikirim sebagai `Authorization: Bearer` di setiap request. Output `Debug` builder tidak memuat token maupun URL, dan tidak ada error yang mengulanginya |
| `max_size(n)` | Berapa koneksi paling banyak yang dibuka pool. Defaultnya 4, dan 0 ditolak |
| `wait_timeout(duration)` | Berapa lama pemanggil menunggu koneksi bebas sebelum mendapat `Error::ConnectionBusy`. Defaultnya 5 detik |
| `request_timeout(duration)` | Berapa lama satu request boleh berjalan, termasuk baris hasil sebuah bacaan. Defaultnya 30 detik, karena `libsql` tidak menetapkan batas. `Duration::MAX` berarti tanpa batas |

Request yang melewati timeout-nya gagal dengan `Error::Driver` dan membuang koneksinya, dan pool tetap berjalan.

## TLS dan Turso Cloud {#tls-and-turso-cloud}

`connect` dan builder hanya membuka URL `http://`. Untuk `https://` atau `libsql://` (Turso Cloud), crate ini tidak membawa stack TLS, karena yang dibawa `libsql` 0.10.0 sudah tua. Bangun `libsql::Database` dengan konektor pilihanmu dan berikan ke `LibsqlDriver::with_database`:

```rust
use kiseri_libsql::LibsqlDriver;

let token = std::env::var("TURSO_AUTH_TOKEN")?;
let database = libsql::Builder::new_remote("https://hogwarts-albus.turso.io".to_owned(), token)
    .connector(https_connector)
    .build()
    .await?;
let driver = LibsqlDriver::with_database(database).max_size(8).build().await?;
```

`https_connector` harus berupa `tower::Service<http::Uri>` untuk `hyper` 0.14, karena itulah versi yang dipakai `libsql` 0.10.0. `hyper-rustls` 0.24 adalah lini yang cocok. Ia dibangun di atas `rustls` 0.21, jadi jalankan `cargo audit` pada pohon dependency-mu sendiri sebelum mengandalkannya. Tambahkan `libsql = { version = "=0.10.0", default-features = false, features = ["remote"] }` ke dependency-mu untuk `libsql::Builder`.

`with_database` mengembalikan builder yang sama, jadi pengaturan pool berfungsi sesudahnya. Lewat jalan ini pula namespace sampai ke driver: panggil `.namespace("name")` pada `libsql::Builder`. `auth_token` pada builder yang dibuat dari database tidak berpengaruh, karena database itu menyimpan tokennya sendiri.

## Transaksi dan jaringan

Setiap statement adalah request HTTP, dan satu bacaan memakai dua, jadi database jarak jauh memakan satu round trip per panggilan. Transaksi menahan sebuah stream di server, dan server mengakhirinya kalau menunggu terlalu lama:

- Stream yang tidak mengirim request selama 10 detik kedaluwarsa.
- Koneksi lain yang menginginkan kunci tulis bisa mengakhiri transaksi yang lebih tua dari 5 detik.

Keduanya muncul sebagai `Error::TransactionAborted` pada panggilan berikutnya. Jaga transaksi tetap pendek dan jangan menunggu hal yang lambat di dalamnya. Isolation level dan access mode transaksi diabaikan, seperti di SQLite.

Koneksi di pool yang menganggur selama 9 detik di-reset sebelum dipakai, karena server melupakan stream setelah 10 detik. Koneksi yang stream-nya dibuang server ikut dibuang.

## Pembatalan

Query yang future atau stream-nya dibuang di tengah jalan membuang koneksinya, dan server menghentikan statement ketika koneksi itu hilang. `CancelStrategy::IgnoreQuery` tidak bisa membiarkannya selesai, dan `KillSession` sama dengan `CancelQuery`. Lihat [Pembatalan](/guide/operations/cancellation).

## Migrasi {#migrations}

Database jarak jauh punya pool koneksi, dan satu koneksi tidak menahan kunci untuk yang lain, jadi migrator menyimpan kuncinya di database itu sendiri. Ia membuat tabel `kiseri_migration_lock` dengan satu baris. Tabel itu punya kolom `id`, `locked_at` (waktu server, dalam detik, saat kunci terakhir diperbarui, atau 0 saat kunci bebas), dan `locked_by` (id acak yang dibuat server untuk setiap run).

Kunci ini adalah lease selama 60 detik:

- Sebuah run mengambil kunci saat kunci bebas atau lease-nya sudah lewat, dan memperbarui lease sebagai pernyataan pertama setiap migrasi, di dalam transaksi migrasi itu. Pengecekan dan migrasinya di-commit atau di-rollback bersama.
- Migrator kedua pada database yang sama menunggu. Ia membaca baris itu, dan hanya menulis saat kunci bebas atau lewat, mencoba lagi setelah jeda yang tumbuh dari 250 milidetik sampai 2 detik. Ia menyerah dengan lock timeout setelah satu jam.
- Run yang mati, misalnya karena kamu menekan Ctrl-C, meninggalkan kuncinya, dan run berikutnya mengambil alih setelah 60 detik. Untuk melepasnya seketika, jalankan pernyataan ini di database:

```sql
update kiseri_migration_lock set locked_at = 0;
```

Kalau run lain mengambil alih kunci saat run ini masih bekerja, pembaruan lease mendapati bahwa kunci itu bukan lagi milikmu. Run berhenti sebelum migrasi berikutnya dengan `MigrationError::LockLost`, sebagai penyebab dari `MigrationError::Failed` yang menyebut migrasi yang tidak berjalan. Migrasi yang sudah selesai tetap tercatat, dan pelepasan kunci run itu membiarkan kunci pemilik baru.

Tidak ada heartbeat. Server me-rollback transaksi yang berumur lebih dari 5 detik saat koneksi lain menulis, bahkan tulisan yang tidak mengubah baris, jadi pembaruan di latar belakang akan menggagalkan setiap migrasi yang panjang. Harganya: satu migrasi (atau pernyataan) yang berjalan lebih lama dari lease saat migrator lain menunggu bisa diambil alih, lalu server me-rollback-nya. Jaga setiap migrasi di bawah satu menit, atau jalankan migrasi panjang saat tidak ada migrator lain yang menunggu. Tabel kunci disembunyikan dari introspeksi.

## Bedanya dari SQLite {#where-it-differs-from-sqlite}

- **Error tidak membawa result code.** Server hanya mengirim result code primer, jadi `DatabaseError::code()` selalu `None`, dan `kind()` dari kegagalan constraint dibaca dari pesan.
- **Teks dengan statement kedua ditolak.** Client menjalankan statement pertama dan membuang sisanya tanpa error, jadi driver memindai teks dan gagal dengan `Multiple statements provided`.
- **Client mem-parse SQL sebelum mengirimnya.** `create temp table`, `vacuum`, dan `pragma` yang tidak dikenal gagal, dan koneksi tidak menyimpan state sendiri, jadi tabel `temp` memang tidak akan bertahan.

## Batasan yang diketahui {#known-limits}

- [Perintah `kiseri`](/guide/cli) menjangkau server libSQL hanya lewat `http://`. URL `libsql://` dan `https://`-nya ditolak sampai `libsql` pindah ke `hyper` 1.
- `sqld` lokal dengan namespace aktif membaca namespace dari label pertama host. Dengan `http://127.0.0.1:8080` label itu `127`, yang bukan namespace, jadi pakai nama seperti `http://hogwarts.localhost:8080`.
- `libsql` 0.10.0 membawa `h2` 0.3.27, yang punya advisory berkeparahan rendah (RUSTSEC-2026-0258) yang tidak bisa diperbaiki lini `hyper` 0.14-nya. Advisory itu hilang ketika `libsql` pindah ke `hyper` 1.
- TLS ke Turso Cloud tidak pernah dijalankan oleh tes proyek ini. Yang tercakup hanya `http://` ke `libsql-server` lokal.
