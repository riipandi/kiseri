---
title: Instalasi
description: Pasang perintah Kiseri, lihat crate apa saja yang membentuk library, dan tambahkan Kiseri beserta driver ke proyek dari crates.io.
---

# Instalasi

Kiseri v0.10.0 ada di crates.io. Perintah `kiseri` menjalankan migration, seed, perintah database, dan query sekali jalan, sedangkan library-nya punya query builder, compiler SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, SQL Server, dan ClickHouse, serta driver yang menjalankan query di semuanya. [Di bawah](#add-the-library) dijelaskan cara menambahkannya ke proyek.

## CLI

Setiap channel memasang binary yang sama.

```sh
brew install riipandi/tap/kiseri   # Homebrew (macOS, Linux)
cargo binstall kiseri-cli          # prebuilt binary through cargo-binstall
cargo install kiseri-cli           # build from source
```

Cek hasil instalasi:

```sh
kiseri --version
```

[Perintah `kiseri`](/guide/cli) memuat semua perintah, key `kiseri.toml`, dan cara binary menemukan database. Binary ini tidak menjangkau DuckDB, karena engine menambah menit pada build dan puluhan megabyte pada binary: bangun sendiri dengan `cargo install kiseri-cli --features duckdb` ([DuckDB](/guide/drivers/official/duckdb#cli)).

### Docker {#docker}

Setiap rilis juga menaruh perintahnya di image pada GitHub Container Registry, untuk `linux/amd64` dan `linux/arm64`. Mount proyekmu di `/work`, tempat image berjalan:

```sh
docker run --rm -v "$PWD:/work" -e DATABASE_URL ghcr.io/riipandi/kiseri:0.5 migration:run
```

Tag-nya `X.Y.Z`, `X.Y`, dan `latest`, rilis terbaru, dan tidak ada yang memakai `v`. Image menjalankan migration SQL dan seed sendiri. Migration Rust dan seed Rust butuh binary-mu sendiri beserta cargo, yang tidak ada di image: lihat [Seed](/guide/cli/seeds#rust-seeds).

## Crate

Library dibagi menurut tugasnya. Setiap crate ada di crates.io.

| Crate | Isinya |
| --- | --- |
| `kiseri` | Query builder, trait `Dialect` beserta compiler default, row, transaksi, dan trait driver. Tidak menyebut database apa pun. Ditambah schema builder, introspeksi schema, dan migrator. Plugin (`WithSchema`, `CamelCase`, `ParseJsonResults`, `DeduplicateJoins`) |
| `kiseri-sqlite` | Dialect SQLite dan drivernya, di atas `rusqlite` |
| `kiseri-postgres` | Dialect PostgreSQL dan drivernya, di atas `tokio-postgres`, dengan runtime async pilihanmu |
| `kiseri-turso` | Dialect Turso dan drivernya, di atas engine `turso` embedded. |
| `kiseri-libsql` | Dialect libSQL dan drivernya, di atas `libsql` lewat HTTP, untuk `libsql-server` atau Turso Cloud jarak jauh. Butuh tokio |
| `kiseri-mysql` | Dialect MySQL dan MariaDB serta drivernya, di atas `mysql_async`, untuk MySQL 8.4 dan MariaDB 10.11 dan yang lebih baru. Butuh tokio |
| `kiseri-duckdb` | Dialect DuckDB dan drivernya, di atas `duckdb` dengan DuckDB 2.0 bawaan. Tidak butuh async runtime. Membangun DuckDB dari source C++, yang memakan beberapa menit |
| `kiseri-mssql` | Dialect SQL Server dan drivernya, di atas `tiberius`, untuk SQL Server 2022 dan 2025. Butuh tokio dan compiler C, karena TLS-nya membangun `aws-lc-sys` |
| `kiseri-clickhouse` | Dialect ClickHouse dan drivernya, di atas client resmi `clickhouse` lewat HTTP, untuk ClickHouse 26.3 dan 26.8. Butuh tokio |
| `kiseri-macros` | `#[derive(FromRow)]`, `#[derive(Table)]`, `migrations!`, dan `seeds!`, di-re-export oleh `kiseri` lewat feature `macros` |
| `kiseri-cli` | Perintah `kiseri`: migration, seed, perintah database, dan query sekali jalan. Juga berupa library, sehingga CLI buatanmu sendiri bisa memakai perintahnya. Lihat [perintah `kiseri`](/guide/cli) |

Halamannya menjelaskan apa yang dibutuhkan tiap driver: [Turso](/guide/drivers/official/turso), [libSQL](/guide/drivers/official/libsql), [MySQL](/guide/drivers/official/mysql), [MariaDB](/guide/drivers/official/mariadb), [DuckDB](/guide/drivers/official/duckdb), [SQL Server](/guide/drivers/official/mssql), dan [ClickHouse](/guide/drivers/official/clickhouse).

## Menambahkan library {#add-the-library}

Tambahkan `kiseri` dan driver untuk databasemu:

```sh
cargo add kiseri kiseri-sqlite
```

Atau tulis dependency-nya di `Cargo.toml` dan pilih feature yang kamu butuhkan:

```toml title="Cargo.toml"
[dependencies]
kiseri = { version = "0.9", features = ["macros", "json", "uuid", "jiff"] }
kiseri-sqlite = { version = "0.9", features = ["json", "uuid", "jiff"] }
```

Untuk Postgres, ganti drivernya. Driver ini berjalan di tokio secara default (`runtime-tokio`), jadi tambahkan tokio untuk `main`-mu. Driver SQLite berjalan di thread-nya sendiri dan tidak butuh runtime async:

```toml title="Cargo.toml"
[dependencies]
kiseri = { version = "0.9", features = ["macros", "json", "uuid", "jiff"] }
kiseri-postgres = { version = "0.9", features = ["json", "uuid", "jiff"] }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

Untuk Turso, tambahkan `kiseri-turso`; ia tidak butuh runtime async. Untuk libSQL, tambahkan `kiseri-libsql` dan tokio, karena client `libsql` panic tanpa reactor tokio:

```toml title="Cargo.toml"
[dependencies]
kiseri = "0.9"
kiseri-turso = "0.9"
```

```toml title="Cargo.toml"
[dependencies]
kiseri = "0.9"
kiseri-libsql = "0.9"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

Untuk MySQL atau MariaDB, tambahkan `kiseri-mysql` dan tokio, karena `mysql_async` panik di executor lain.:

```toml title="Cargo.toml"
[dependencies]
kiseri = "0.9"
kiseri-mysql = "0.9"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

Untuk DuckDB, tambahkan `kiseri-duckdb`. Ia tidak butuh async runtime, tetapi mengompilasi DuckDB dari source: sekitar tiga menit dengan cache dingin, dan binary puluhan megabyte. Pakai `default-features = false` kalau kamu hanya butuh SQL-nya:

```toml title="Cargo.toml"
[dependencies]
kiseri = "0.9"
kiseri-duckdb = "0.9"
```

Untuk SQL Server, tambahkan `kiseri-mssql` dan tokio, karena `tiberius` berjalan di tokio. TLS-nya mengompilasi library C (`aws-lc-sys`), jadi build butuh compiler C:

```toml title="Cargo.toml"
[dependencies]
kiseri = "0.9"
kiseri-mssql = "0.9"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

Untuk ClickHouse, tambahkan `kiseri-clickhouse` dan tokio:

```toml title="Cargo.toml"
[dependencies]
kiseri = "0.9"
kiseri-clickhouse = "0.9"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

Kiseri butuh Rust 1.90 atau lebih baru. Sebelum 1.0 tidak ada backward compatibility: rilis yang mengubah API menaikkan nomor minor, dan API lama langsung dihapus, bukan dijadikan deprecated. `"0.9"` hanya mengambil rilis patch, jadi baca [catatan rilis](/releases) sebelum pindah ke minor berikutnya.

Halaman menjelaskan branch `main`, yang bisa lebih maju dari rilis yang kamu pakai. Untuk mencoba isi `main`, clone repositori di sebelah proyekmu (`git clone https://github.com/riipandi/kiseri`, Git 2.29 atau lebih baru) dan bergantung padanya lewat path, misalnya `kiseri = { path = "../kiseri/crates/kiseri" }`. Dependency `git = "..."` tidak bisa dipakai: repositori ini memakai format objek SHA-256 milik Git, sedangkan Cargo hanya bisa mengambil repositori SHA-1.

:::tip Versi database
Postgres butuh server versi 17 atau lebih baru, MySQL server 8.4 atau lebih baru, MariaDB server 10.11 atau lebih baru, SQL Server 2022 atau lebih baru, ClickHouse 26.3 atau lebih baru, dan driver SQLite dan DuckDB membundel SQLite 3.55.0 dan DuckDB 2.0.1. Lihat [Versi database yang didukung](/guide/limitations#supported-database-versions) untuk setiap database.
:::

### Feature {#features}

`kiseri-sqlite`, `kiseri-postgres`, `kiseri-mysql`, `kiseri-mssql`, `kiseri-duckdb`, dan `kiseri-clickhouse` punya satu feature default, `driver`, yang membangun driver beserta library yang dibungkusnya. Semua feature lain mati secara default dan menambahkan konversi, derive, atau logging:

| Crate | Feature | Menambahkan |
| --- | --- | --- |
| `kiseri` | `json` | `Value::Json`, di atas `serde_json` |
| `kiseri` | `uuid` | `Value::Uuid`, di atas `uuid` |
| `kiseri` | `jiff` | `Value::Date`, `Value::Time`, `Value::DateTime`, dan `Value::Timestamp`, di atas `jiff` |
| `kiseri` | `macros` | `#[derive(FromRow)]`, `#[derive(Table)]`, `migrations!`, yang menanamkan sebuah folder [migration](/guide/migrations/rust#embed-a-folder-with-migrations), dan `seeds!`, yang melakukan hal sama untuk seed. Atribut field `#[kiseri(json)]` milik derive juga butuh `json` |
| `kiseri` | `tracing` | Satu event `tracing` untuk setiap query yang berjalan: lihat [Logging query](/guide/operations/logging) |
| `kiseri-sqlite`, `kiseri-postgres`, `kiseri-mysql`, `kiseri-mssql`, `kiseri-duckdb`, `kiseri-clickhouse` | `driver` (default) | `SqliteDriver` dan `rusqlite`, `PostgresDriver` dengan `tokio-postgres`, `deadpool`, dan trait I/O milik tokio, `MysqlDriver` dengan `mysql_async`, `deadpool`, dan tokio, `MssqlDriver` dengan `tiberius`, `deadpool`, dan tokio, `DuckdbDriver` dengan `duckdb` dan DuckDB bawaan, atau `ClickhouseDriver` dengan `clickhouse` dan tokio. Matikan dengan `default-features = false` untuk menyisakan dialect saja: lihat [Driver](/guide/drivers#compile-only-use-without-the-driver) |
| `kiseri-postgres` | `runtime-tokio` (default) | `TokioRuntime` dan `PostgresDriver::connect(url)`, yang berjalan di tokio |
| `kiseri-postgres` | `runtime-smol` | `SmolRuntime`, di atas `async-io` dan `async-net`. Boleh aktif bersama `runtime-tokio`; builder memilih salah satu. Matikan feature default untuk berjalan tanpa runtime tokio: lihat [Driver Postgres](/guide/drivers/official/postgres) |
| `kiseri-postgres` | `tls` | `PostgresDriverBuilder::tls(connector)`, untuk connector dari `postgres-native-tls` atau `tokio-postgres-rustls`: lihat [Driver Postgres](/guide/drivers/official/postgres#tls) |
| `kiseri-postgres` | `neon` | TLS bawaan untuk host di bawah `neon.tech`, dan pengaturan pooler untuk host pooled Neon. Mengaktifkan `tls`: lihat [Neon](/guide/drivers/official/neon) |
| `kiseri-mysql` | `tls` | Koneksi terenkripsi, TLS 1.2 dan 1.3 di atas `rustls` dan `ring`, diminta dengan `require_ssl=true` di URL, untuk MySQL dan MariaDB: lihat [Driver MySQL](/guide/drivers/official/mysql#tls) |
| `kiseri-sqlite`, `kiseri-postgres`, `kiseri-mysql`, `kiseri-mssql`, `kiseri-duckdb`, `kiseri-clickhouse`, `kiseri-turso`, `kiseri-libsql` | `json`, `uuid`, `jiff` | Mengaktifkan feature bernama sama di `kiseri`, dan membuat driver meng-bind serta men-decode nilai-nilai itu. Postgres memetakannya ke tipe native-nya, MySQL mem-bind JSON dan UUID sebagai teks serta men-decode kolom `json` dan kolom tanggal dan waktu, SQL Server mem-bind UUID sebagai `uniqueidentifier` dan JSON sebagai teks serta membaca tanggal dan waktu dari tipe tanggalnya, DuckDB mem-bind JSON dan UUID sebagai teks dan membacanya kembali sebagai teks, ClickHouse memakai tipenya sendiri dan membaca array, map, dan tuple sebagai JSON, dan yang lain menyimpannya sebagai teks atau blob |
| `kiseri-turso` | `sync` | `TursoSync` dan `TursoDriverBuilder::sync`, yang menjaga file lokal tetap sejalan dengan database Turso jarak jauh. Menambah `tokio`, `hyper`, dan `rustls`: lihat [Driver Turso](/guide/drivers/official/turso#sync-with-turso-cloud) |

Aktifkan feature nilai yang sama di `kiseri` dan di crate driver yang kamu pakai. Tanpa itu, varian `Value`-nya tidak ada.

### Selanjutnya

- [Query builder](/guide/query-builder) menunjukkan cara query dikompilasi, lengkap dengan SQL yang dihasilkan.
- [Menjalankan query](/guide/running-queries) menghubungkan driver dan menjalankannya.
- [Schema builder](/guide/schema) membuat tabel dan index, dan [migration](/guide/migrations) menjalankan perubahan itu secara berurutan.
- [Perintah `kiseri`](/guide/cli) menjalankan migration dan seed dari terminal.
