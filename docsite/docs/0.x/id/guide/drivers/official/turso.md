---
title: Driver Turso
description: Buka database Turso embedded, enkripsi, jalankan dengan MVCC, sinkronkan dengan Turso Cloud, dan ketahui apa bedanya dari SQLite.
---

# Driver Turso

`kiseri-turso` menjalankan Kiseri di atas database Turso embedded, berupa file atau memori di dalam prosesmu. Turso adalah tulis ulang SQLite dalam Rust, jadi tidak ada library C yang perlu dibangun, dan crate ini tidak butuh runtime async. Crate ini memakai dialect SQLite dari `kiseri-sqlite` tanpa `rusqlite` dan mengekspornya ulang sebagai `SqliteDialect`, jadi satu dependency sudah cukup.

:::warning Rilis di v0.2.0
Crate-nya sudah ada di repositori dan lulus seluruh suite driver, tetapi belum ada di crates.io sampai v0.2.0. Turso menyebut enginenya beta, dan `kiseri-turso` mengunci engine itu ke pre-release yang persis.
:::

## Instalasi

```toml
[dependencies]
kiseri = "0.1"
kiseri-turso = "0.2"
```

`json`, `uuid`, dan `jiff` meneruskan fitur `kiseri` yang bernama sama, seperti di [`kiseri-sqlite`](/guide/installation#features). Fitur `sync` mengaktifkan [sinkronisasi dengan Turso Cloud](#sync-with-turso-cloud). Fitur ini mati secara default, karena menambah `tokio`, `hyper`, dan `rustls`.

## Versi yang didukung {#supported-versions}

`kiseri-turso` bergantung pada `turso` di versi persis `=0.9.0-pre.10`, rilis pertama yang bisa menginterupsi statement yang sedang berjalan. Engine itu beta milik Turso sendiri, dan catatan rilis mereka, bukan Kiseri, yang menjelaskan apa yang berubah di dalamnya. Kiseri tidak menetapkan versi minimum dan tidak mengecek versi saat runtime. CI menjalankan suite driver bersama pada versi itu di memori dan di file, dan tes sync pada server sync lokal dari rilis `v0.9.0-pre.9`.

## Membuka database {#open-a-database}

```rust
use kiseri::Kiseri;
use kiseri_turso::{SqliteDialect, TursoDriver};

let file = TursoDriver::open("hogwarts.db").await?;
let db = Kiseri::new(SqliteDialect::new(file));

let memory = TursoDriver::in_memory()
    .await?
    .acquire_timeout(std::time::Duration::from_secs(1));
let scratch = Kiseri::new(SqliteDialect::new(memory));
```

| Konstruktor | Fungsinya |
| --- | --- |
| `TursoDriver::open(path)` | Membuka file database di `path` dan membuatnya kalau belum ada |
| `TursoDriver::in_memory()` | Membuka database in-memory privat. Ia hidup selama driver dan klonnya |
| `TursoDriver::builder(path)` | Pembukaan yang sama dengan opsi: [`encryption`](#encryption), [`mvcc`](#mvcc), dan [`sync`](#sync-with-turso-cloud). `build().await` membukanya |
| `.acquire_timeout(duration)` | Berapa lama pemanggil menunggu koneksi sebelum mendapat `Error::ConnectionBusy`. Defaultnya 5 detik |

`open` dan `in_memory` bersifat `async`, karena engine menunggu I/O untuk membuka file. Keduanya tidak butuh runtime: executor apa pun bisa dipakai.

## Satu koneksi di thread sendiri {#one-connection-on-its-own-thread}

Statement yang tidak melakukan I/O tidak pernah mengembalikan kendali ke executor async, jadi satu-satunya cara menghentikannya adalah menginterupsinya dari thread lain. Karena itu driver menaruh satu koneksinya di thread sendiri (bernama `kiseri-turso`). Future sebuah query menunggu balasan tanpa memblokir executormu. Pemanggil kedua menunggu koneksi, dan mendapat `Error::ConnectionBusy` kalau acquire timeout habis lebih dulu.

Ketika future atau stream sebuah query dibuang di tengah jalan, `CancelQuery` dan `KillSession` sama-sama memanggil interrupt engine, dan `IgnoreQuery` membiarkan statement selesai. Penulisan yang diinterupsi di dalam transaksi hanya membatalkan statement itu; `commit` berikutnya gagal, dan driver melaporkan `Error::TransactionAborted`. Lihat [Pembatalan](/guide/operations/cancellation).

## Bedanya dari SQLite {#where-it-differs-from-sqlite}

Query dikompilasi ke SQL yang sama seperti di SQLite, dan nilai disimpan dengan cara yang sama ([Bagaimana SQLite menyimpan nilai](/guide/drivers/official/sqlite#how-sqlite-stores-values)). Perbedaan berikut sampai ke kodemu:

- **Error tidak membawa result code.** `DatabaseError::code()` selalu `None`, karena crate `turso` hanya menyimpan pesannya. `kind()` dari kegagalan constraint (unique, foreign key, not null, check) dibaca dari pesan, dan pelanggaran primary key terbaca sebagai unique. Lihat [Error](/guide/operations/errors).
- **Teks dengan statement kedua ditolak.** Turso menjalankan statement pertama dari sebuah string dan membuang sisanya tanpa error, jadi driver memindai teks lebih dulu dan gagal dengan `Multiple statements provided`, seperti `kiseri-sqlite`. Badan `begin ... end` dari `create trigger` boleh memuat `;`.
- **Pengaturan transaksi diabaikan.** Isolation level dan access mode tidak berpengaruh, seperti di SQLite.
- **Foreign key mati secara default**, seperti di SQLite. Jalankan `pragma foreign_keys = on` pada koneksi kalau kamu menginginkannya.
- **Statement yang gagal membiarkan transaksi tetap terbuka**, jadi rollback atau pakai savepoint, seperti di SQLite.

## Enkripsi {#encryption}

`encryption(cipher, hex_key)` membuat dan membuka file yang terenkripsi saat disimpan:

```rust
let key = std::env::var("HOGWARTS_DB_KEY")?; // 64 hex digits for aegis256
let driver = TursoDriver::builder("hogwarts.db")
    .encryption("aegis256", key)
    .build()
    .await?;
```

Cipher-nya adalah `aegis128l`, `aegis128x2`, `aegis128x4`, `aegis256`, `aegis256x2`, `aegis256x4`, `aes128gcm`, dan `aes256gcm`. Cipher 128-bit memakai kunci 32 digit hex dan cipher 256-bit memakai 64. Cipher berupa string yang dicek engine, jadi cipher yang ditambahkan Turso berfungsi tanpa rilis baru di sini.

Setiap masalah pada cipher atau kunci adalah error dari `build`, bukan dari query berikutnya: cipher yang tidak dikenal, kunci dengan panjang salah atau bukan hex, kunci yang tidak membuka file, atau file yang ditulis dengan cipher lain. Kiseri memeriksa sendiri kuncinya sebelum engine melihatnya (digit hex dalam byte utuh, dan panjang yang dibutuhkan cipher), dan kunci yang salah gagal dengan pesan tetap yang tidak memuat bagian apa pun darinya. Output `Debug` builder tidak memuat kunci, dan tidak ada error crate yang mengulanginya.

Turso menyebut fitur ini eksperimental, dan ia punya batas yang perlu kamu ketahui sebelum memakainya:

- Header file tidak dienkripsi.
- Kamu tidak bisa merotasi kunci, dan tidak bisa mengenkripsi file biasa di tempat. Buat file-nya terenkripsi sejak awal.
- Turso tidak menyimpan kuncinya. Simpan di tempat lain, karena kunci yang hilang berarti file yang hilang.
- Builder menghapus kunci dari memori saat dibuang tanpa `build`. `build` menyerahkan string kunci ke engine tanpa salinan kedua, dan engine menyimpan salinan sendiri yang tidak ia hapus (bug upstream, [tursodatabase/turso#12841](https://github.com/tursodatabase/turso/issues/12841)), jadi kunci bisa bertahan lebih lama dari builder di memori proses.

## MVCC {#mvcc}

`mvcc(true)` mengalihkan file ke multi-version concurrency control milik Turso, sehingga koneksi bisa menulis bersamaan:

```rust
let driver = TursoDriver::builder("hogwarts.db").mvcc(true).build().await?;
```

Kamu memulai transaksi konkuren dengan SQL mentah, `begin concurrent`, karena Kiseri memulai transaksinya sendiri dengan `begin` biasa. Dua penulis yang mengubah baris berbeda sama-sama commit. Dua yang mengubah baris yang sama mendapat `Error::Database` dengan kind `Other` dan pesan `Write-write conflict`, dan transaksi yang kalah hilang. Kiseri tidak punya error kind untuk ini, jadi cocokkan pada pesannya.

Mode ini disimpan di file. File tetap MVCC saat kamu membukanya lagi tanpa opsi ini, file `-log` muncul di sampingnya, dan SQLite biasa tidak bisa membacanya. Tanpa opsi ini, `begin concurrent` gagal.

## Sinkronisasi dengan Turso Cloud {#sync-with-turso-cloud}

Fitur `sync` menjadikan file lokal replika dari database Turso jarak jauh:

```rust
use kiseri_turso::TursoDriver;

let token = std::env::var("TURSO_AUTH_TOKEN")?;
let driver = TursoDriver::builder("hogwarts.db")
    .sync("libsql://hogwarts-albus.turso.io", token)
    .pull_timeout(std::time::Duration::from_secs(60))
    .build()
    .await?;
let sync = driver.sync().expect("built with sync");
sync.pull().await?;
// ... run queries through the driver, then send them:
sync.push().await?;
```

`driver.sync()` mengembalikan handle `TursoSync` dengan empat panggilan:

| Panggilan | Fungsinya |
| --- | --- |
| `pull()` | Membawa masuk perubahan jarak jauh. Mengembalikan `true` kalau ada yang masuk |
| `push()` | Mengirim perubahan lokalmu. Tidak ada yang keluar dari mesin sampai kamu memanggilnya |
| `checkpoint()` | Memindahkan write-ahead log ke file database |
| `stats()` | Penghitung status sync (`DatabaseSyncStats`) |

Kalau file-nya kosong, `build` mengunduh database jarak jauh ke dalamnya.

Aturan berikut penting dalam praktik:

- `push` mengirim perubahan sebagai statement, jadi kalau dua replika mengubah baris yang sama, push terakhir yang menang.
- `pull` atau `checkpoint` menunggu transaksi yang terbuka di file, jadi akhiri dulu.
- `pull_timeout` (30 detik secara default, dan `Duration::MAX` untuk tanpa batas) membatasi berapa lama `pull` menunggu. Lewat batas itu, `pull` mengembalikan `Error::Driver` yang menyebut penulisan yang terbuka. Engine tidak bisa dihentikan di tengah jalan, jadi panggilannya terus berjalan, dan setiap panggilan sync gagal dalam 25 ms dengan `Error::Driver` sampai ia selesai. `checkpoint`, `push`, dan `stats` tidak punya timeout sendiri.
- File yang disinkronkan tidak bisa sekaligus terenkripsi atau memakai MVCC. `build` gagal untuk kombinasi itu.
- Setiap kegagalan client sync adalah `Error::Driver`. Output `Debug` builder dan error tidak memuat token maupun URL.
- Client sync tidur dengan timer tokio, jadi setiap panggilan berjalan di thread sendiri di bawah runtime milik crate. Kamu tidak butuh runtime tokio sendiri, tetapi fitur ini menambahkan `tokio` ke build-mu.

Turso menyebut sync-nya beta. Tes berjalan pada server sync lokal (biner `tursodb` dari rilis Turso sendiri), tidak pernah pada Turso Cloud, jadi apa yang ditambahkan cloud di atasnya, seperti autentikasi, tidak tercakup.

## Batasan yang diketahui {#known-limits}

Kiseri tidak menghasilkan ini, tetapi kamu bisa menjangkaunya dengan [SQL mentah](/guide/query-builder/raw-sql), dan ini berbeda dari SQLite:

- `create trigger ... instead of` ditolak.
- Tabel `without rowid` butuh flag eksperimental, lalu hanya menerima insert dan select.
- `attach`, `vacuum` di tempat, `auto_vacuum`, dan materialized view butuh flag eksperimentalnya. `vacuum` pada database memori gagal.
- Statement tulis yang dimulai saat penulisan lain masih berjalan di koneksi yang sama mengembalikan `Busy`.
- `journal_mode` selain WAL diabaikan tanpa error, `locking_mode` selain `exclusive` gagal, dan `query_only = on` gagal (pakai `= 1`).
- `load_extension` dinonaktifkan, dan extension SQLite yang bisa dimuat serta FTS3 sampai FTS5 tidak ada di build ini.
- Fungsi `collate` kustom selain `binary`, `nocase`, dan `rtrim` tidak ada.
- `insert` ke view gagal dengan `no such table`, padahal SQLite mengatakan view tidak bisa diubah.
- Teks harus UTF-8 yang valid. Byte yang tidak valid menjadi U+FFFD.

[Halaman kompatibilitas Turso](https://github.com/tursodatabase/turso/blob/main/COMPAT.md) mencantumkan sisanya.
