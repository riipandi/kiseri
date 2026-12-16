---
title: Instalasi
description: Pasang perintah Kiseri, lihat crate apa saja yang membentuk library, dan tambahkan Kiseri beserta driver ke proyek dari checkout lokal.
---

# Instalasi

Kiseri belum dirilis. Crate yang dipublikasikan (0.0.0) belum punya API, dan binary yang dipublikasikan hanya mencetak versinya. Di repositori, perintah `kiseri` menjalankan migration, seed, perintah database, dan query sekali jalan, sedangkan library-nya sudah punya query builder, compiler SQLite dan Postgres, serta driver yang menjalankan query di keduanya. [Di bawah](#try-the-library) dijelaskan cara memakainya sebelum rilis pertama (v0.1.0).

## CLI

Channel berikut memasang binary yang sama setelah v0.1.0 dirilis. Sampai saat itu, yang terpasang adalah 0.0.0, yang hanya mencetak versinya, jadi [build perintahnya dari checkout](/guide/cli#install) kalau ingin memakainya.

```sh
brew install riipandi/tap/kiseri   # Homebrew (macOS, Linux)
cargo binstall kiseri-cli          # prebuilt binary through cargo-binstall
cargo install kiseri-cli           # build from source
```

Cek hasil instalasi:

```sh
kiseri --version
```

[Perintah `kiseri`](/guide/cli) memuat semua perintah, key `kiseri.toml`, dan cara binary menemukan database.

## Crate

Library dibagi menurut tugasnya. Setiap nama sudah dipesan di crates.io pada versi 0.0.0, yang belum punya API. Di repositori, crate yang bertanda "Jalan" sudah menjalankan query sekarang.

| Crate | Isinya | Di repositori |
| --- | --- | --- |
| `kiseri` | Query builder, trait `Dialect` beserta compiler default, row, transaksi, dan trait driver. Tidak menyebut database apa pun. Ditambah schema builder, introspeksi schema, dan migrator. Plugin (`WithSchema`, `CamelCase`, `ParseJsonResults`, `DeduplicateJoins`) | Jalan |
| `kiseri-sqlite` | Dialect SQLite dan drivernya, di atas `rusqlite` | Jalan |
| `kiseri-postgres` | Dialect PostgreSQL dan drivernya, di atas `tokio-postgres`, dengan runtime async pilihanmu | Jalan |
| `kiseri-macros` | `#[derive(FromRow)]` dan `migrations!`, di-re-export oleh `kiseri` lewat feature `macros` | Jalan |
| `kiseri-turso` | Driver Turso, di atas `turso` (rewrite SQLite dalam Rust dari Turso), untuk database embedded | Belum ada API |
| `kiseri-libsql` | Driver libSQL, di atas `libsql`, untuk database Turso Cloud jarak jauh | Belum ada API |
| `kiseri-cli` | Perintah `kiseri`: migration, seed, perintah database, dan query sekali jalan. Juga berupa library, sehingga CLI buatanmu sendiri bisa memakai perintahnya | Jalan. Lihat [perintah `kiseri`](/guide/cli) |

## Mencoba library {#try-the-library}

`cargo add kiseri` mengambil 0.0.0 dari crates.io, yang belum punya API. Pakai checkout repositori sebagai gantinya. Dependency `git = "..."` tidak bisa dipakai: repositori ini memakai format objek SHA-256 milik Git, sedangkan Cargo hanya bisa mengambil repositori SHA-1. Clone di sebelah proyekmu dengan Git 2.29 atau lebih baru:

```sh
git clone https://github.com/riipandi/kiseri
```

Lalu tambahkan `kiseri` dan driver untuk databasemu sebagai path dependency. Checkout sebuah tag atau commit di clone-nya kalau kamu tidak mau mengikuti target yang bergerak, karena nama dan signature bisa berubah:

```toml title="Cargo.toml"
[dependencies]
kiseri = { path = "../kiseri/crates/kiseri", features = ["macros", "json", "uuid", "jiff"] }
kiseri-sqlite = { path = "../kiseri/crates/kiseri-sqlite", features = ["json", "uuid", "jiff"] }
```

Untuk Postgres, ganti drivernya. Driver ini berjalan di tokio secara default (`runtime-tokio`), jadi tambahkan tokio untuk `main`-mu. Driver SQLite berjalan di thread-nya sendiri dan tidak butuh runtime async:

```toml title="Cargo.toml"
[dependencies]
kiseri = { path = "../kiseri/crates/kiseri", features = ["macros", "json", "uuid", "jiff"] }
kiseri-postgres = { path = "../kiseri/crates/kiseri-postgres", features = ["json", "uuid", "jiff"] }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

Kiseri butuh Rust 1.100 atau lebih baru. Pantau [rilis](https://github.com/riipandi/kiseri/releases) untuk melihat rilis pertama yang membawa API-nya.

:::tip Versi database
Postgres butuh server versi 17 atau lebih baru, dan driver SQLite membundel SQLite 3.55.0. Lihat [Versi database yang didukung](/guide/limitations#supported-database-versions) untuk setiap database.
:::

### Feature {#features}

Setiap crate driver punya satu feature default, `driver`, yang membangun driver beserta library yang dibungkusnya. Semua feature lain mati secara default dan menambahkan konversi, derive, atau logging:

| Crate | Feature | Menambahkan |
| --- | --- | --- |
| `kiseri` | `json` | `Value::Json`, di atas `serde_json` |
| `kiseri` | `uuid` | `Value::Uuid`, di atas `uuid` |
| `kiseri` | `jiff` | `Value::Date`, `Value::Time`, `Value::DateTime`, dan `Value::Timestamp`, di atas `jiff` |
| `kiseri` | `macros` | `#[derive(FromRow)]` dan `migrations!`, yang menanamkan sebuah folder [migration](/guide/migrations/rust#embed-a-folder-with-migrations). Atribut field `#[kiseri(json)]` milik derive juga butuh `json` |
| `kiseri` | `tracing` | Satu event `tracing` untuk setiap query yang berjalan: lihat [Logging query](/guide/operations/logging) |
| `kiseri-sqlite`, `kiseri-postgres` | `driver` (default) | `SqliteDriver` dan `rusqlite`, atau `PostgresDriver` dengan `tokio-postgres`, `deadpool`, dan trait I/O milik tokio. Matikan dengan `default-features = false` untuk menyisakan dialect saja: lihat [Driver](/guide/drivers#compile-only-use-without-the-driver) |
| `kiseri-postgres` | `runtime-tokio` (default) | `TokioRuntime` dan `PostgresDriver::connect(url)`, yang berjalan di tokio |
| `kiseri-postgres` | `runtime-smol` | `SmolRuntime`, di atas `async-io` dan `async-net`. Boleh aktif bersama `runtime-tokio`; builder memilih salah satu. Matikan feature default untuk berjalan tanpa runtime tokio: lihat [Driver Postgres](/guide/drivers/official/postgres) |
| `kiseri-postgres` | `tls` | `PostgresDriverBuilder::tls(connector)`, untuk connector dari `postgres-native-tls` atau `tokio-postgres-rustls`: lihat [Driver Postgres](/guide/drivers/official/postgres#tls) |
| `kiseri-sqlite`, `kiseri-postgres` | `json`, `uuid`, `jiff` | Mengaktifkan feature bernama sama di `kiseri`, dan membuat driver meng-bind serta men-decode nilai-nilai itu. Postgres memetakannya ke tipe native-nya, dan SQLite menyimpannya sebagai teks atau blob |

Aktifkan feature nilai yang sama di `kiseri` dan di crate driver yang kamu pakai. Tanpa itu, varian `Value`-nya tidak ada.

### Selanjutnya

- [Query builder](/guide/query-builder) menunjukkan cara query dikompilasi, lengkap dengan SQL yang dihasilkan.
- [Menjalankan query](/guide/running-queries) menghubungkan driver dan menjalankannya.
- [Schema builder](/guide/schema) membuat tabel dan index, dan [migration](/guide/migrations) menjalankan perubahan itu secara berurutan.
- [Perintah `kiseri`](/guide/cli) menjalankan migration dan seed dari terminal.
