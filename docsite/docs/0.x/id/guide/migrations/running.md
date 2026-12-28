---
title: Menjalankan migration
description: "Jalankan migration dengan perintah kiseri atau Migrator: batch, rollback, status, hook, pengecekan sebelum run, error, lock, dan tabel migration."
---

# Menjalankan migration

Migration dijalankan dari terminal dengan [perintah `kiseri`](/guide/cli), atau dari kodemu dengan `Migrator`. Perintah itu menggerakkan `Migrator`, jadi sebuah migration berperilaku sama di kedua cara, dan pengecekan, error, lock, serta tabel yang dijelaskan di bawah berlaku untuk keduanya. Untuk menulis file-nya lebih dulu, lihat [Migration SQL](/guide/migrations/sql) dan [Migration Rust](/guide/migrations/rust).

## Dari command line

Setiap perintah dipetakan ke satu method `Migrator`, dan masing-masing mencetak satu baris untuk setiap migration yang dijalankan. Ikuti tautan perintah untuk flag, output, dan konfigurasi yang dibacanya; semuanya ada di [panduan CLI](/guide/cli).

| Perintah | Method |
| --- | --- |
| [`kiseri migration:run`](/guide/cli/migrations#migrationrun) | `migrate_to_latest()` |
| [`kiseri migration:rollback`](/guide/cli/migrations#migrationrollback) | `rollback_batch()`. `--step N` adalah `migrate_down(n)` dan `--to <name>` adalah `migrate_to(name)` |
| [`kiseri migration:reset`](/guide/cli/migrations#migrationreset) | `reset()` |
| [`kiseri migration:fresh`](/guide/cli/migrations#migrationfresh) | Menghapus setiap tabel dan view, lalu menjalankan `migrate_to_latest()` |
| [`kiseri migration:status`](/guide/cli/migrations#migrationstatus) | `status()`, dicetak sebagai tabel |

Perintah ini juga menulis file migration ([`migration:create`](/guide/cli/migrations#migrationcreate), yang memilih template create-table atau alter-table dari namanya) dan membaca folder dengan `read_sql_dir`. Folder yang berisi migration Rust diserahkan ke binary milikmu yang memanggil `kiseri_cli::run`: lihat [migration Rust di panduan CLI](/guide/cli/migrations#rust-migrations).

## Dari kodemu

`Migrator` menerima database dan daftar migration, lalu menjalankannya. Daftarnya bisa didapat dengan tiga cara: membaca folder saat runtime atau menyusunnya sendiri (keduanya di bawah), atau menanam folder ke binary dengan [`migrations!`](/guide/migrations/rust#embed-a-folder-with-migrations).

### Membaca file SQL saat runtime

`read_sql_dir` membaca file `.sql` dalam sebuah folder saat program berjalan. Cocok untuk tool yang tidak di-build ulang untuk setiap migration. Ia mengabaikan file lain, seperti README, dan mengembalikan error untuk file `.rs`, karena program yang sudah dikompilasi tidak bisa memuat kode Rust saat runtime. Folder atau file symlink adalah error. Pakai `migrations!` untuk folder yang berisi migration Rust.

```rust
use kiseri::migration::read_sql_dir;

let migrations = read_sql_dir("migrations")?;
```

### Menyusun sendiri

`Migration::sql(file_name, text)` dan `Migration::rust(file_name, source, up)` membuat migration dari teks dan fungsi yang sudah kamu pegang, seperti cara sebuah test membuatnya. Seperti query builder, keduanya tidak pernah gagal: nama file yang salah atau file SQL yang salah disimpan, dan `Migrator` mengembalikannya sebelum menjalankan apa pun.

### Menjalankan migration

`Migrator::new(&db, migrations)` menerima database dan daftarnya. Program ini menerapkan setiap migration yang tertunda dalam satu batch, di SQLite:

```rust
use kiseri::Kiseri;
use kiseri_sqlite::SqliteDialect;
use kiseri::migration::Migrator;
use kiseri_sqlite::SqliteDriver;

#[tokio::main]
async fn main() -> kiseri::Result<()> {
    let db = Kiseri::new(SqliteDialect::new(SqliteDriver::open("hogwarts.db")?));

    let migrator = Migrator::new(&db, kiseri::migrations!("migrations"));
    let applied = migrator.migrate_to_latest().await?;
    println!("{} migrations applied", applied.len());
    Ok(())
}
```

Untuk Postgres, bangun `db` dari `PostgresDriver` dan `PostgresDialect` seperti di [Driver Postgres](/guide/drivers/official/postgres); migration dan `Migrator` tetap sama.

Setiap operasi mengembalikan daftar migration yang dijalankannya. Setiap `MigrationResult` punya `name` migration, `direction`-nya (`Up` atau `Down`), `batch`-nya, dan berapa lama `duration`-nya. Run yang tidak punya pekerjaan mengembalikan daftar kosong.

| Method | Fungsinya |
| --- | --- |
| `migrate_to_latest()` | Menerapkan setiap migration yang tertunda, berurutan menurut version, sebagai satu batch |
| `migrate_up()` | Menerapkan migration tertunda berikutnya, sebagai batch tersendiri |
| `migrate_down(n)` | Me-rollback `n` migration terakhir yang sudah diterapkan, dari yang terbaru |
| `migrate_to(name)` | Naik atau turun sampai `name` menjadi yang terakhir diterapkan |
| `rollback_batch()` | Me-rollback setiap migration dari batch terakhir |
| `reset()` | Me-rollback setiap migration yang sudah diterapkan |
| `status()` | Membaca posisi setiap migration, tanpa mengubah apa pun |

### Batch dan rollback

Batch adalah kumpulan migration yang diterapkan oleh satu run. Jalankan `migrate_to_latest` pada database yang tertinggal tiga migration, dan ketiganya berbagi batch 1. Run berikutnya yang menerapkan sesuatu menjadi batch 2. `rollback_batch` membatalkan batch terbaru secara utuh, yang biasanya kamu inginkan setelah deploy yang salah.

```rust
let results = migrator.rollback_batch().await?;
println!("{} rolled back", results.len());
```

Migration dibatalkan oleh `down`-nya. Rollback yang sampai ke migration tanpa `down` gagal dengan `MigrationError::Irreversible` sebelum apa pun dijalankan, sehingga batch tidak pernah dibatalkan setengah.

### Status

`status()` mencantumkan setiap migration berurutan menurut version beserta posisinya. Ia membaca database, tidak membuat tabel, dan tidak mengambil lock; database yang belum pernah di-migrate menampilkan semua migration sebagai pending.

```rust
for status in migrator.status().await? {
    println!("{} {:?}", status.name, status.state);
}
```

```text
00000001_create_house_table Pending
00000002_create_wizard_table Pending
00000003_sort_the_first_years Pending
```

Setelah `migrate_to_latest`, state-nya menjadi `Applied`, dan `batch` serta `executed_at` memuat batch dan waktu jalannya. Keempat state-nya:

| State | Artinya |
| --- | --- |
| `Applied` | Sudah berjalan, dan file-nya tidak berubah |
| `Pending` | Belum berjalan |
| `Changed` | Sudah berjalan, tetapi file-nya berubah sejak itu |
| `Missing` | Sudah berjalan, tetapi file-nya hilang |

### Hook

Tiga hook mengawasi sebuah run. Hook adalah fungsi biasa yang berjalan di task yang menjalankan migration, jadi mulai task sendiri kalau sebuah hook perlu await sesuatu.

```rust
let migrator = Migrator::new(&db, kiseri::migrations!("migrations"))
    .on_migrating(|info| println!("running {} ({:?})", info.name, info.direction))
    .on_migrated(|result| println!("ran {} in batch {}", result.name, result.batch))
    .on_failed(|info, error| eprintln!("{} failed: {error}", info.name));
```

`on_migrating` dan `on_failed` menerima `MigrationInfo` (nama, version, arah, dan batch), dan `on_migrated` menerima `MigrationResult`.

## Pengecekan sebelum run

Sebelum sebuah run mengubah apa pun, `Migrator` membandingkan daftar yang kamu berikan dengan tabelnya. Masalah menghentikan run dan menyebut migration-nya:

| Pengecekan | Error | Override |
| --- | --- | --- |
| File migration yang sudah diterapkan berubah. Kiseri menyimpan checksum SHA-256 dari teks file | `ChecksumMismatch` | `.ignore_checksum(true)`, untuk perbaikan darurat pada migration yang sudah berjalan |
| Migration pending punya version lebih rendah daripada yang sudah diterapkan | `OutOfOrder` | `.allow_unordered(true)`, yang menjalankannya menurut urutan version dalam batch baru |
| Migration yang sudah diterapkan tidak punya file di daftar | `Missing` | Kembalikan file-nya |
| Rollback sampai ke migration tanpa `down` | `Irreversible` | Tulis `down`-nya |
| Dua file berbagi version, nama file atau file SQL tidak bisa di-parse | `DuplicateVersion`, `InvalidName`, `Parse` | Perbaiki file-nya |

`migrate_to` juga mengembalikan `NotFound` untuk nama yang tidak ada di migration yang sudah diterapkan maupun yang pending.

## Error

Operasi yang gagal mengembalikan `Error::Migration`, yang memuat `MigrationError`. Ketika sebuah migration sendiri gagal, variannya adalah `Failed`. Ia menyebut migration-nya, mengatakan apakah sedang naik atau turun, membawa error database sebagai `cause`, dan mencantumkan migration yang selesai sebelumnya di `completed`.

```rust
use kiseri::Error;
use kiseri::migration::MigrationError;

match migrator.migrate_to_latest().await {
    Ok(results) => println!("{} applied", results.len()),
    Err(Error::Migration(error)) => match &*error {
        MigrationError::Failed { migration, completed, cause, .. } => {
            println!("{migration} failed after {} migrations: {cause}", completed.len());
        }
        other => println!("{other}"),
    },
    Err(other) => return Err(other),
}
```

```text
00000001_create_house_table failed after 0 migrations: database error: no such table: spell_book (code 1)
```

Ketika file sebuah migration berubah setelah dijalankan, pesannya menampilkan kedua checksum:

```text
migration error: migration `00000001_create_house_table` was applied with checksum 5a715d3b... but its file is now 83e64dcb...
```

## Dua run bersamaan

Dua salinan aplikasi yang menjalankan migration saat start, seperti pada rolling deploy, tidak boleh menerapkan migration yang sama dua kali. Setiap operasi menahan satu koneksi selama seluruh run dan mengambil lock di atasnya lebih dulu.

- **Postgres** mengambil advisory lock. Migrator kedua melakukan polling, menunggu 100 ms di antara percobaan, dan menyerah setelah satu jam dengan `MigrationError::LockTimeout`, yang menyebut berapa lama ia menunggu. Ketika yang pertama selesai, yang kedua mendapati tidak ada yang tersisa untuk dikerjakan. Polling, bukan satu panggilan yang memblokir, mencegah migrator yang menunggu membuat deadlock dengan yang lain ketika ia menjalankan `create index concurrently`. Pooler dalam transaction mode tidak bisa memegang lock ini, jadi run lewat pooler gagal dengan `MigrationError::NoSession`: lihat [Di belakang transaction pooler](/guide/drivers/official/postgres#transaction-pooler).
- **MySQL** melakukan polling `get_lock(name, 0)` setiap 100 ms dan membaca jawabannya, jadi migrator yang menunggu tidak pernah terblokir di dalam server. Namanya adalah `kiseri_migration_` diikuti nama database, dipotong sampai 64 karakter, nama terpanjang yang diterima MySQL. Ia menyerah setelah satu jam dengan `MigrationError::LockTimeout`. Lock itu milik session dan hilang bersamanya.
- **SQLite** punya satu koneksi, yang ditahan migrator selama run.
- **libSQL** menyimpan lease 60 detik di sebuah tabel database, yang diperbarui migrator di awal setiap migrasi. Run yang lease-nya diambil alih run lain berhenti dengan `MigrationError::LockLost`. Lihat [libSQL](/guide/drivers/official/libsql#migrations).

Kalau future sebuah run di-drop di tengah jalan, sesinya ditutup, jadi lock tidak pernah tertinggal. Men-drop sebuah run tidak membatalkan migration yang sudah selesai.

## Tabel migration

`Migrator` membuat `kiseri_migration` pada run pertama, dengan bentuk berikut:

| Kolom | Tipe | Isinya |
| --- | --- | --- |
| `name` | `varchar(255)`, primary key | Nama migration |
| `version` | `bigint` | Version-nya |
| `batch` | `integer` | Batch tempat ia dijalankan |
| `checksum` | `varchar(64)` | SHA-256 dari teks file-nya |
| `executed_at` | `timestamp` | Kapan ia dijalankan, dari `current_timestamp` database, sehingga semua mesin berbagi satu jam |
| `execution_time_ms` | `integer` | Berapa lama ia berjalan |

`.table("name")` pada `Migrator` memilih nama tabel lain, atau `schema.table`. Nama tanpa schema dibuat di, dan dibaca dari, schema aktif koneksi di Postgres. `get_tables()` tidak menyertakan tabel bernama `kiseri_migration` kecuali kamu meminta tabel internal. Tabel yang kamu ganti namanya dengan `.table(...)` dicantumkan seperti tabel lain kecuali kamu memberikan nama yang sama sebagai `DatabaseMetadataOptions::migration_table` ke `get_tables_with`: [Schema builder](/guide/schema/introspection) menunjukkan caranya.

## Selanjutnya

- [Perintah `kiseri`](/guide/cli) menjalankan, me-rollback, dan memeriksa migration dari terminal.
- [Schema builder](/guide/schema) adalah yang dipanggil sebuah migration Rust.
- [Transaksi](/guide/transactions) menjelaskan koneksi pin yang dipakai sebuah run.
- [Error](/guide/operations/errors) mencantumkan sisa `kiseri::Error`.
