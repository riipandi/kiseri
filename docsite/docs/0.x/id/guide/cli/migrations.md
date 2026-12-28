---
title: Perintah migration
description: Buat, jalankan, rollback, reset, segarkan, periksa, dan beri nomor ulang migration dari terminal, dan jalankan migration Rust lewat binary-mu sendiri.
---

# Perintah migration

Setiap perintah migration menjalankan [`Migrator`](/guide/migrations). Format file, batch, dan checksum ada di [halaman migration](/guide/migrations).

## migration:create {#migrationcreate}

`kiseri migration:create <name> [--timestamp] [--rust]` menulis file baru di folder migration dan membuat foldernya kalau belum ada. Ia tidak pernah menimpa file.

Namanya snake case: `a-z`, `0-9`, dan `_`, paling banyak 200 karakter. Nama juga menentukan template:

| Nama | Template |
| --- | --- |
| `create_<table>_table` | `create table <table>` di bagian up, `drop table` di bagian down |
| `add_<column>_to_<table>` atau `<column>_to_<table>` | `alter table <table> add column <column>` di bagian up, `drop column` di bagian down. `_to_` yang terakhir memisahkan nama, jadi sebuah kolom boleh mengandungnya |
| yang lain | bagian up dan down kosong |

Versinya adalah nomor urut berikutnya: satu di atas versi sequential tertinggi di folder, sebagai delapan digit (`00000001`). Celah tidak diisi. `--timestamp`, atau `naming = "timestamp"` di `kiseri.toml`, menulis versi `YYYYMMDDHHMMSS` UTC sebagai gantinya. Satu folder memakai satu bentuk: perintah gagal kalau folder berisi jenis yang lain, dan menyuruhmu menjalankan [`migration:fix`](#migrationfix) atau memberi `--timestamp`. `--rust` menulis file `.rs` dengan fungsi `up` dan `down` sebagai ganti file `.sql`; lihat [Migration Rust](#rust-migrations).

## migration:run {#migrationrun}

`kiseri migration:run [--seed] [--allow-unordered] [--ignore-checksum]` menerapkan setiap migration yang tertunda berdasarkan urutan versi, sebagai satu batch. Ia mencetak satu baris per migration, dan `nothing to migrate` kalau tidak ada yang perlu dikerjakan.

```text
migrated  00000001_create_house_table  (0 ms)
migrated  00000002_create_wizard_table  (0 ms)
```

| Flag | Artinya |
| --- | --- |
| `--seed` | Jalankan [seed](/guide/cli/seeds#seedrun) setelah migration. Seed dibaca lebih dulu, jadi seed yang tidak bisa di-parse menghentikan perintah sebelum migration apa pun berjalan |
| `--allow-unordered` | Terima migration tertunda yang urutannya sebelum yang sudah diterapkan. `allow_unordered = true` di `kiseri.toml` melakukan hal yang sama |
| `--ignore-checksum` | Jangan bandingkan checksum migration yang sudah diterapkan |

Tanpa `--allow-unordered`, migration yang ditambahkan di belakang yang sudah diterapkan adalah error:

```text
error: migration error: migration `00000002_create_wizard_table` is pending but `00000003_create_spell_table`, a later version, already ran
```

File yang sudah diterapkan lalu diedit juga error, dan `migration:status` menampilkannya sebagai `changed`:

```text
error: migration error: migration `00000001_create_house_table` was applied with checksum f6fd0bae7dbf28175cc026c0927e4d1e101d6a671f63a4ce6c6ce0a728d93f3b but its file is now bd1d58ab8265d3f41b46afd50d70c0d928303504ff8e126e477adf9cb3ecda0a
```

Di Postgres, migrator kedua yang mulai ketika yang lain memegang lock migration akan menunggunya, dan menyerah setelah satu jam dengan `waited 3600s for the migration lock and gave up: another migrator holds it` (`MigrationError::LockTimeout`) sebelum menyentuh database. Di MySQL lock-nya adalah `get_lock`, yang di-poll dengan cara yang sama, dan migration tidak atomik: lihat [Database yang tidak bisa me-rollback DDL](/guide/migrations#databases-that-cannot-roll-back-ddl). SQLite punya satu koneksi dan tidak mengambil lock.

Pooler Postgres dalam transaction mode tidak bisa memegang lock ini, jadi perintah yang menjalankan migration menolaknya sebelum terhubung atau menghapus apa pun. Berikan URL direct lewat `--database-url`: lihat [Di belakang transaction pooler](/guide/cli/configuration#transaction-pooler).

## migration:rollback {#migrationrollback}

`kiseri migration:rollback [--step <N> | --to <NAME>] [--force] [--ignore-checksum]` membatalkan migration dari yang terbaru, menjalankan bagian down masing-masing. Ia meminta [konfirmasi](/guide/cli/database#the-confirmation-on-destructive-commands) ketika database bukan lokal.

| Bentuk | Yang di-rollback |
| --- | --- |
| tanpa flag | Batch terakhir, seluruhnya |
| `--step 2` | Dua migration terakhir yang diterapkan |
| `--to 00000001_create_house_table` | Semua yang lebih baru dari migration itu, sehingga ia menjadi yang terakhir diterapkan. Migration yang belum diterapkan (tertunda, atau tidak ada namanya) adalah error, dan tidak ada yang berjalan: `--to` tidak pernah menerapkan migration |

`--step` dan `--to` tidak bisa digabung. Rollback yang sampai ke migration tanpa bagian down gagal sebelum mengubah apa pun, jadi batch tidak pernah dibatalkan setengah. Ia mencetak `rolled back  <name>  (<n> ms)` per migration, atau `nothing to roll back`.

## migration:reset {#migrationreset}

`kiseri migration:reset [--force] [--ignore-checksum]` me-rollback setiap migration yang diterapkan. Ia meminta [konfirmasi](/guide/cli/database#the-confirmation-on-destructive-commands) ketika database bukan lokal.

## migration:fresh {#migrationfresh}

`kiseri migration:fresh [--seed] [--force]` men-drop setiap tabel dan view di schema saat ini, lalu menjalankan semua migration. Tabel migration ikut hilang. Ia mencetak baris `dropped  <name>` untuk setiap objek, lalu baris dari `migration:run`:

```text
dropped  house
dropped  kiseri_migration
dropped  wizard
migrated  00000001_create_house_table  (0 ms)
migrated  00000002_create_wizard_table  (0 ms)
seeded  sort_houses  (0 ms)
```

Di Postgres setiap objek di-drop dengan `cascade`; di MySQL, yang tidak punya `cascade`, ia men-drop view dalam satu statement dan tabel dalam statement lain, sehingga server mengurutkannya menurut foreign key, dan kegagalan di tengah jalan meninggalkan sebagian yang sudah di-drop, karena DDL langsung di-commit; di SQLite perintah ini mematikan `foreign_keys` selama proses drop dan memulihkannya sesudahnya; di SQL Server, yang tidak punya `cascade`, ia lebih dulu men-drop foreign key setiap tabel, lalu view dan tabel satu per satu, dan setiap drop adalah statement tersendiri; di ClickHouse ia men-drop dictionary, lalu view, lalu tabel, satu per satu; di DuckDB, yang men-drop satu objek per statement dan menolak tabel yang disebut foreign key tabel lain, ia men-drop view, lalu tabel dalam beberapa putaran, lalu sequence di schema saat ini, sehingga sequence milik sebuah key sudah hilang sebelum `migration:run` berikutnya. File migration dan seed dibaca sebelum apa pun di-drop, jadi folder yang rusak gagal dengan database yang utuh. Perintah ini dijaga dengan cara yang sama seperti `migration:reset`. [Batasan yang diketahui](/guide/cli#known-limits) mendaftar apa yang tidak ia drop.

## migration:status {#migrationstatus}

`kiseri migration:status` mencetak setiap migration berdasarkan urutan versi dan tidak mengubah apa pun:

```text
name                          state    batch  applied at
00000001_create_house_table   applied  1      2026-12-14 06:16:37
00000002_create_wizard_table  pending  -      -
```

Statusnya adalah `applied`, `pending`, `changed` (sudah berjalan, tetapi filenya berubah sejak itu), atau `missing` (sudah berjalan, tetapi filenya hilang). `applied at` memakai jam database sendiri; di Postgres ia juga menampilkan pecahan detik (`2026-12-14 06:16:37.123456`), jadi contoh di atas terlihat berbeda di sana. Folder tanpa migration mencetak `no migrations`.

## migration:fix {#migrationfix}

`kiseri migration:fix` mengganti nama setiap file ber-versi timestamp ke nomor urut bebas berikutnya, berdasarkan urutan timestamp, seperti `fix` milik goose. Ia hanya menyentuh file. Pakai setelah merge branch meninggalkan file timestamp di antara yang bernomor: perintah yang menjalankan migration menolak folder yang berisi keduanya, dan `migration:fix` adalah jalan keluarnya.

```text
renamed  20261214060640_create_wizard_table.sql  ->  00000003_create_wizard_table.sql
```

Checksum mencakup teks file, bukan namanya, jadi migration yang sudah berjalan lalu diganti namanya tetap cocok. Namun barisnya di tabel migration masih menyimpan nama lama, dan run berikutnya akan melaporkannya hilang. Perintah ini memberi peringatan untuk setiap file seperti itu di stderr; ganti `name` dan `version` di baris itu supaya cocok. Ia gagal sebelum mengganti nama apa pun kalau nama target sudah ada, dan mencetak `nothing to fix` kalau tidak ada file dengan versi timestamp.

## Migration Rust {#rust-migrations}

Binary `kiseri` tidak bisa memuat kode Rust, jadi ia tidak bisa menjalankan migration Rust sendiri. Sebagai gantinya, proyekmu membangun binary sendiri yang membawa migration, dan `kiseri` menyerahkan perintah kepadanya.

Ketika folder migration berisi file `.rs`, perintah yang menjalankan migration (`migration:run`, `rollback`, `reset`, `fresh`, `status`, dan `database:reset`) memulai `[migrations] runner` dan keluar dengan exit code-nya. `migration:create` dan `migration:fix` hanya menyentuh file dan tidak pernah mendelegasikan. Tanpa `runner`, perintah gagal dan menyebut key-nya:

```text
error: /home/harry/hogwarts/migrations holds Rust migrations, which the `kiseri` binary cannot run; set `runner` under `[migrations]` in kiseri.toml to the command that runs your binary, such as `runner = "cargo run --bin migrate --"`
```

Runner dipecah menjadi kata seperti shell memecahnya, tetapi tidak ada shell yang menjalankannya: kutip mengelompokkan kata, backslash di luar kutip mengambil karakter berikutnya, dan tidak ada yang di-expand kecuali `${VAR}`, yang dibaca di dalam setiap kata setelah pemecahan, jadi nilai dengan spasi tetap satu kata. Kutip yang tidak ditutup adalah error saat config dimuat. Sebelum memulai runner, `kiseri` mencetak perintahnya ke stderr (`running cargo run --bin migrate -- -c /home/harry/hogwarts/kiseri.toml migration:run`), dengan password dari URL database apa pun disembunyikan. Runner dimulai di direktori config dengan command line-mu, tanpa `-c`, `-D`, dan `--env-file`, dan file config yang ditemukan sebagai `-c <absolute path>` (dan file env, kalau kamu menyebutnya, sebagai `--env-file <absolute path>`). Runner yang memulai `kiseri` lagi gagal alih-alih berputar.

Binary yang dimulai runner memanggil `kiseri_cli::run` dengan migration dan seed (`Vec` kosong kalau tidak ada; [seed Rust](/guide/cli/seeds#rust-seeds) sampai ke sana dengan cara yang sama). `src/bin/migrate.rs` ini menyematkan sebuah folder dengan `migrations!` (lihat [Migration](/guide/migrations/rust#embed-a-folder-with-migrations)), yang butuh feature `macros` dari `kiseri` dan `build.rs` yang dijelaskan halaman itu:

```rust
use std::process::ExitCode;

fn main() -> ExitCode {
    kiseri_cli::run(kiseri::migrations!("migrations"), Vec::new())
}
```

```toml
[migrations]
runner = "cargo run --quiet --bin migrate --"
```

Dengan folder `migrations` yang berisi `00000001_create_house_table.sql` dan `00000002_sort_the_first_years.rs`, `kiseri` sekarang menjangkau keduanya:

```text
$ kiseri migration:run
migrated  00000001_create_house_table  (0 ms)
migrated  00000002_sort_the_first_years  (0 ms)
$ kiseri migration:rollback
rolled back  00000002_sort_the_first_years  (0 ms)
rolled back  00000001_create_house_table  (0 ms)
```

`run` menerima command line yang sama dengan `kiseri` dan mencetak output yang sama, jadi kamu juga bisa memanggil binary-mu langsung: `cargo run --bin migrate -- migration:status`. Ia mengembalikan exit code yang diteruskan dari `main`.

:::warning Percayai config
Runner adalah command line yang dibaca dari `kiseri.toml`, dan `kiseri` menemukan file itu dengan menelusuri ke atas dari working directory, jadi ia bisa berada di folder induk. Di folder yang berisi migration Rust, `migration:run`, `rollback`, `reset`, `fresh`, `status`, dan `database:reset` mengeksekusinya. Perlakukan `kiseri.toml` dari repositori yang kamu clone seperti Makefile: baca `runner`-nya sebelum menjalankan perintah migration di sana.
:::
