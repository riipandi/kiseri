---
title: Perintah Kiseri
description: Instal binary kiseri, sesi pertama, flag yang diterima setiap perintah, daftar perintah beserta halamannya, dan apa yang belum bisa dilakukan perintah ini.
---

# Perintah `kiseri`

`kiseri` menjalankan migration, seed, dan query sekali jalan dari terminal, serta membuat atau men-drop database. Ia tidak menambahkan logika migration sendiri: setiap perintah migration menjalankan [`Migrator`](/guide/migrations), dan CLI menyediakan flag, konfigurasi, output, dan konfirmasi untuk perintah yang destruktif.

Perintah diberi nama `<group>:<verb>`, seperti `migration:run` atau `seed:create`.

Perintah dibagi menurut apa yang kamu kerjakan. Setiap halaman di bawah membahas satu grup, dan tabel di bawah [Daftar perintah](#commands) menautkan setiap perintah.

| Halaman | Baca ini kalau |
| --- | --- |
| [Konfigurasi](/guide/cli/configuration) | Kamu menyiapkan `kiseri.toml`, file `.env`, atau URL database, atau menjalankan `init` |
| [Perintah migration](/guide/cli/migrations) | Kamu membuat, menjalankan, me-rollback, atau memeriksa migration, atau menjalankan migration Rust lewat binary-mu sendiri |
| [Seed](/guide/cli/seeds) | Kamu menulis atau menjalankan file seed |
| [Perintah database](/guide/cli/database) | Kamu membuat, men-drop, atau me-reset database, dan ingin tahu kapan `kiseri` meminta konfirmasi |
| [Perintah `sql`](/guide/cli/sql) | Kamu menjalankan satu statement dan mencetak hasilnya |
| [Completion dan exit code](/guide/cli/completions) | Kamu menyiapkan shell completion, atau menulis skrip yang bergantung pada exit code |
| [Embedding dan feature](/guide/cli/embedding) | Kamu memasukkan perintah ke CLI-mu sendiri, atau membangun binary dengan satu driver |

## Instal {#install}

Instal binary dengan Cargo, atau dengan Homebrew atau cargo-binstall: [Instalasi](/guide/installation) memuat daftar channel-nya.

```sh
cargo install kiseri-cli
kiseri --version
```

```text
kiseri 0.8.0
```

Binary sebuah rilis membawa enam driver: SQL Server, MySQL dan MariaDB (satu driver), Postgres, SQLite, Turso, dan libSQL lewat `http://`. DuckDB adalah yang ketujuh, di balik feature `duckdb` yang dilewatkan rilis: bangun sendiri dengan `--features duckdb` ([DuckDB](/guide/drivers/official/duckdb#cli)). ClickHouse adalah yang kedelapan, di balik feature `clickhouse`, yang juga dilewatkan rilis. Untuk membangun satu dengan driver tunggal, lihat [Cargo feature](/guide/cli/embedding#cargo-features).

## Percobaan pertama

Sesi ini membuat database SQLite dengan dua tabel, memuat beberapa row, lalu membacanya kembali. Path yang dicetak perintah bersifat absolut; contohnya menampilkan path itu di bawah `/home/harry/hogwarts`.

```sh
mkdir hogwarts && cd hogwarts
kiseri init
```

```text
created /home/harry/hogwarts/kiseri.toml
created /home/harry/hogwarts/migrations
```

`kiseri init` menulis `kiseri.toml` dengan setiap key dikomentari, dan folder `migrations/` yang kosong. Taruh database di file `.env` di sebelahnya, supaya connection string tidak ikut ke version control:

```sh
echo 'DATABASE_URL=sqlite:hogwarts.db' > .env
kiseri migration:create create_house_table
kiseri migration:create create_wizard_table
```

```text
created /home/harry/hogwarts/migrations/00000001_create_house_table.sql
created /home/harry/hogwarts/migrations/00000002_create_wizard_table.sql
```

Setiap file adalah template yang dibuat dari namanya. Isi kedua bagian di setiap file:

```sql
-- +kiseri-up
create table house (
    id integer primary key,
    name text not null unique
);

-- +kiseri-down
drop table house;
```

```sql
-- +kiseri-up
create table wizard (
    id integer primary key,
    first_name text not null,
    last_name text not null,
    house_id integer references house (id)
);

-- +kiseri-down
drop table wizard;
```

Jalankan keduanya dan lihat posisi masing-masing:

```sh
kiseri migration:run
kiseri migration:status
```

```text
migrated  00000001_create_house_table  (0 ms)
migrated  00000002_create_wizard_table  (0 ms)
name                          state    batch  applied at
00000001_create_house_table   applied  1      2026-12-14 06:16:37
00000002_create_wizard_table  applied  1      2026-12-14 06:16:37
```

Tambahkan seed, jalankan, lalu query hasilnya:

```sh
kiseri seed:create sort_houses
```

Tulis row-nya ke `seeds/sort_houses.sql`. Seed tidak punya marker, dan sebaiknya aman dijalankan dua kali, karena tidak ada yang mencatat bahwa ia sudah berjalan:

```sql
insert or ignore into house (id, name) values (1, 'Gryffindor'), (2, 'Ravenclaw');
insert or ignore into wizard (id, first_name, last_name, house_id) values
    (1, 'Harry', 'Potter', 1),
    (2, 'Hermione', 'Granger', 1),
    (3, 'Luna', 'Lovegood', 2);
```

```sh
kiseri seed:run
kiseri sql "select w.first_name, w.last_name, h.name as house from wizard w join house h on h.id = w.house_id order by w.id"
```

```text
seeded  sort_houses  (0 ms)
first_name  last_name  house
----------  ---------  ----------
Harry       Potter     Gryffindor
Hermione    Granger    Gryffindor
Luna        Lovegood   Ravenclaw
(3 rows)
```

## Flag global

Empat flag berlaku di setiap perintah, sebelum atau sesudah namanya.

| Flag | Artinya |
| --- | --- |
| `-c, --config <FILE>` | Pakai file config ini, bukan `kiseri.toml` terdekat. Path relatif dihitung dari working directory |
| `-D, --dir <DIR>` | Jalankan seolah dimulai di direktori ini. `-c` dan `--env-file` yang relatif dihitung darinya |
| `--env-file <FILE>` | Muat file ini, bukan `.env` di sebelah config. Nilainya menang atas environment process. File yang tidak ada adalah error. Lihat [file `.env`](/guide/cli/configuration#naming-an-env-file) |
| `--database-url <URL>` | Hubungkan ke database ini, mendahului semua sumber URL lainnya |

`kiseri --version` mencetak versi, dan `kiseri help <command>` atau `kiseri <command> --help` mencetak flag sebuah perintah.

## Daftar perintah {#commands}

| Perintah | Fungsinya |
| --- | --- |
| [`init`](/guide/cli/configuration#init) | Tulis `kiseri.toml` dan folder migration yang kosong |
| [`completions <shell>`](/guide/cli/completions#completions) | Cetak skrip shell completion |
| [`migration:create <name>`](/guide/cli/migrations#migrationcreate) | Tulis file migration baru |
| [`migration:run`](/guide/cli/migrations#migrationrun) | Terapkan setiap migration yang tertunda |
| [`migration:rollback`](/guide/cli/migrations#migrationrollback) | Rollback batch terakhir, N terakhir, atau sampai migration tertentu |
| [`migration:reset`](/guide/cli/migrations#migrationreset) | Rollback semua migration |
| [`migration:fresh`](/guide/cli/migrations#migrationfresh) | Drop setiap tabel dan view, lalu jalankan semua migration |
| [`migration:status`](/guide/cli/migrations#migrationstatus) | Daftar setiap migration beserta statusnya |
| [`migration:fix`](/guide/cli/migrations#migrationfix) | Beri nomor ulang migration timestamp ke dalam urutan sequential |
| [`seed:create <name>`](/guide/cli/seeds#seedcreate) | Tulis file seed baru (`--rust` untuk seed Rust) |
| [`seed:run`](/guide/cli/seeds#seedrun) | Jalankan seed berdasarkan urutan nama |
| [`database:create`](/guide/cli/database#databasecreate) | Buat database yang disebut URL |
| [`database:drop`](/guide/cli/database#databasedrop) | Drop database itu |
| [`database:reset`](/guide/cli/database#databasereset) | Drop, buat lagi, lalu jalankan semua migration |
| [`schema:generate`](/guide/cli/schema#schemagenerate) | Tulis struct `Table` untuk setiap tabel dan view di database |
| [`sql <query>`](/guide/cli/sql) | Jalankan satu statement dan cetak hasilnya |

## Batasan yang diketahui {#known-limits}

- **TLS mempercayai sertifikat yang disertakan, dan otoritas privat hanya lewat `sslrootcert`.** `require_ssl=true` untuk MySQL dan MariaDB, serta `sslmode=verify-ca` atau `verify-full` untuk Postgres, memeriksa sertifikat server terhadap daftar `webpki-roots`, bukan store milik sistem. Untuk server yang ditandatangani otoritas privat, sebut sertifikat root-nya dengan `sslrootcert=<path>` di URL. MySQL dan MariaDB tidak punya `verify-ca`: nama host harus cocok dengan sertifikat. Lihat [Konfigurasi](/guide/cli/configuration#mysql-over-tls).
- **`prefer` dan `require` di Postgres tidak memeriksa sertifikat.** `prefer` adalah default kalau URL tidak punya `sslmode`, dan ia kembali ke teks biasa kalau server tidak menawarkan TLS. Pakai `sslmode=verify-ca` atau `verify-full` untuk memeriksanya. `allow` ditolak. Lihat [Postgres lewat TLS](/guide/cli/configuration#postgres-over-tls).
- **`migration:fresh` meninggalkan beberapa objek.** Ia men-drop tabel dan view di schema saat ini. Type, sequence (kecuali di DuckDB, yang men-drop sequence di schema saat ini), function, schema lain, dan materialized view yang tidak bergantung pada tabel yang di-drop tetap ada. Pakai `database:reset` kalau kamu ingin semuanya hilang.
- **`migration:run --seed` di `sqlite::memory:` memakai database kedua.** `migration:run` menjalankan seed di koneksinya sendiri, dan database in-memory hanya ada di dalam satu koneksi, jadi seed tidak menemukan tabel. Pakai file, atau `migration:fresh --seed`, yang menjalankan seed di koneksi yang sama dengan migrasinya.
- **Seed Rust butuh binary-mu sendiri.** Binary `kiseri` menjalankan seed SQL sendiri dan menyerahkan seed Rust ke `[migrations] runner`, seperti pada migration Rust ([Seed](/guide/cli/seeds#rust-seeds)).
- **Runner belum diuji di Windows.** Penyerahan migration dan seed Rust ke `[migrations] runner` baru dijalankan di macOS dan Linux.
- **libSQL lewat TLS belum didukung.** URL `libsql://` dan `https://` ditolak, karena CLI belum membawa connector TLS. Pakai URL `http://`, seperti `sqld` lokal atau proxy di depan database.

## Langkah berikutnya

- [Migration](/guide/migrations) membahas format file, `Migrator`, batch, checksum, dan tabel migration yang dikerjakan setiap perintah di atas.
- [Driver](/guide/drivers) menjelaskan driver yang dibuka perintah-perintah itu.
- [Instalasi](/guide/installation) mendaftar channel instalasi dan crate-nya.
