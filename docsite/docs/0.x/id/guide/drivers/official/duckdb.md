---
title: Driver DuckDB
description: Buka file DuckDB atau database in-memory, buat key dari sequence, dan lihat cara kerja satu koneksi, transaksi, error, dan nilai, serta apa yang tidak bisa dijalankan DuckDB.
---

# Driver DuckDB

`kiseri-duckdb` menjalankan Kiseri di DuckDB, database analitik embedded yang berjalan di dalam prosesmu, seperti SQLite. Crate ini punya dialect DuckDB (query compiler, adapter, dan introspector) dan driver di atas crate resmi `duckdb`. Driver menyimpan satu koneksi di thread sendiri dan tidak butuh async runtime, jadi executor apa pun bisa dipakai.

DuckDB membaca SQL yang ditulis Kiseri secara default, dengan `"` di sekitar identifier dan placeholder `$1`, jadi compiler-nya sama dengan yang lain. Yang berbeda adalah daftar hal yang tidak bisa dijalankan DuckDB, yang ditolak compiler saat query dikompilasi, dan beberapa kebiasaan engine yang dihaluskan driver. Halaman ini membahas keduanya.

## Instalasi {#install}

```toml
[dependencies]
kiseri = "0.9"
kiseri-duckdb = "0.9"
```

Crate ini punya feature berikut:

- `driver` aktif secara default. Ia membangun `DuckdbDriver` dan DuckDB itu sendiri, dari source C++. Dengan `default-features = false`, crate-nya hanya dialect: `DuckdbDialect::compile_only()` mengompilasi SQL DuckDB, dan tidak ada kode C++ yang dibangun.
- `json`, `uuid`, dan `jiff` menyalakan feature `kiseri` yang bernama sama dan membuat driver mem-bind dan men-decode nilai-nilai itu: lihat [Nilai](#values).

:::warning Build-nya lambat dan binary-nya besar
DuckDB dikompilasi dari source ke dalam binary-mu. Build pertama memakan sekitar tiga menit dengan cache dingin, dibanding sekitar 18 detik untuk driver SQLite, dan program kecil membesar jadi sekitar 47 MB setelah di-strip, dibanding sekitar 2 MB dengan SQLite. Build berikutnya memakai ulang engine yang sudah dikompilasi sampai dependency berubah. Crate `duckdb` juga membawa `arrow` beserta dependency-nya. Kalau yang dibutuhkan sebuah crate hanya dialect-nya, pakai `default-features = false`. Binary `kiseri` dari rilis tidak menyertakan DuckDB karena alasan yang sama: lihat [Perintah `kiseri`](#cli).
:::

## Versi yang didukung {#supported-versions}

`kiseri-duckdb` mengunci `duckdb` di `=1.20001.0`, yang membawa DuckDB 2.0.1, dan hanya versi itu yang diuji CI. Nomor versi crate-nya menyandikan versi engine, jadi kenaikan minor `duckdb` mengganti engine, dan Kiseri tidak pernah mengambilnya sendiri. DuckDB 2.0 adalah rilis long-term support, didukung sampai Oktober 2027 paling tidak. Kiseri tidak mendukung DuckDB 1.x. File database yang dibuat 2.0 tidak bisa dibaca 1.x. Cargo tidak bisa mencegah crate lain di tree-mu meminta `duckdb` yang berbeda, jadi pakai satu saja.

## Membuka database {#open}

`DuckdbDriver::open(path)` membuka sebuah file dan membuatnya kalau belum ada, dan `DuckdbDriver::open_in_memory()` membuka database in-memory privat yang hidup selama driver dan klon-nya ada:

```rust
use kiseri::Kiseri;
use kiseri_duckdb::{DuckdbDialect, DuckdbDriver};

let file = DuckdbDriver::open("hogwarts.duckdb")?;
let db = Kiseri::new(DuckdbDialect::new(file));

let scratch = Kiseri::new(DuckdbDialect::new(DuckdbDriver::open_in_memory()?));
```

`DuckdbDriver::builder(path)` mengembalikan `DuckdbDriverBuilder` untuk pengaturan lainnya, dan `open(path)` sama dengan `builder(path).build()`:

| Method | Mengatur | Default |
| --- | --- | --- |
| `read_only(bool)` | Membuka file hanya-baca. Penulisan gagal, begitu juga membuka file yang dipegang proses lain untuk menulis. Database in-memory tidak bisa hanya-baca | Baca dan tulis |
| `threads(n)` | Berapa thread yang dipakai DuckDB untuk menjalankan satu query | Pilihan DuckDB sendiri |
| `max_memory(limit)` | Berapa memori yang boleh dipakai DuckDB, ditulis seperti DuckDB menulis ukuran: `"2GB"`, `"512MB"` | Pilihan DuckDB sendiri |
| `acquire_timeout(duration)` | Berapa lama pemanggil menunggu koneksi sebelum `Error::ConnectionBusy` | 5 detik |

```rust
use std::time::Duration;

use kiseri::Kiseri;
use kiseri_duckdb::{DuckdbDialect, DuckdbDriver};

let driver = DuckdbDriver::builder("hogwarts.duckdb")
    .threads(2)
    .max_memory("1GB")
    .acquire_timeout(Duration::from_secs(2))
    .build()?;
let db = Kiseri::new(DuckdbDialect::new(driver));
```

`build()` gagal kalau file tidak bisa dibuka (path yang salah, file yang dipegang proses lain, file yang bukan database DuckDB), kalau ada pengaturan yang tidak valid, dan kalau proses ini sudah membuka file itu.

## Satu penulis dan satu koneksi {#connection}

DuckDB mengizinkan satu proses menulis sebuah file pada satu waktu, dan di dalam proses itu satu instance engine per file. Driver mengikuti aturan itu:

- **Satu koneksi di worker thread.** Setiap statement berjalan di sana, berurutan. Pemanggil kedua menunggu koneksi dan mendapat `Error::ConnectionBusy` kalau acquire timeout habis lebih dulu. Koneksi bebas lagi begitu nilai yang memegangnya di-drop, termasuk future query yang dibatalkan di tengah jalan. DuckDB tetap menjalankan satu query di banyak thread, jadi satu koneksi memakai semua core untuk satu statement.
- **File dibuka sekali per proses.** `open` kedua pada file yang sama gagal dengan `Error::Driver` selama driver pertama, atau klon-nya, masih hidup, karena dua instance engine di satu file kehilangan penulisan tanpa error. Klon driver-nya, atau bagikan `Kiseri`-nya, jangan membuka lagi. Database `:memory:` bersifat privat dan tidak pernah bentrok.
- **Proses kedua tidak bisa menulis file itu.** File lock DuckDB menolaknya.

```text
driver error: this process already has that DuckDB file open; use the driver that holds it
```

Migrator tidak mengambil lock di DuckDB, karena satu penulis itu sudah membuat migrasi dalam satu proses berjalan berurutan dan file lock menolak proses lain.

## Key dari sequence {#sequence-key}

DuckDB tidak punya `auto_increment`, `serial`, atau `generated .. as identity`. Key datang dari sequence, dan kolomnya punya default `nextval` dari sequence itu. Kiseri tidak punya builder untuk sequence, jadi `create sequence` ditulis sebagai SQL mentah, dan `default_to` menerima pemanggilan `nextval`:

```rust
use kiseri::sql;

sql::raw("create sequence wizard_id").execute(&db).await?;
db.schema()
    .create_table("wizard")
    .add_column_with("id", "bigint", |col| {
        col.primary_key().default_to(sql::raw("nextval('wizard_id')"))
    })
    .add_column_with("first_name", "varchar", |col| col.not_null())
    .add_column_with("last_name", "varchar", |col| col.not_null().unique())
    .execute()
    .await?;

let harry = db
    .insert_into("wizard")
    .values([("first_name", "Harry".into()), ("last_name", "Potter".into())])
    .returning(["id"])
    .execute_take_first_or_throw()
    .await?;
println!("{}", harry.get::<i64>("id")?);
```

```text
1
```

Tidak ada `insert_id`: DuckDB tidak punya last-insert-id, jadi `insert_id` selalu `None`, dan `returning` adalah cara membaca key. Introspector membaca default yang memanggil `nextval(..)` sebagai kolom auto-increment tanpa nilai default, jadi [`schema:generate`](/guide/cli/schema) dan typed layer memperlakukannya sebagai key yang dibuat database.

Sequence adalah objek schema tersendiri, dan ia hidup lebih lama dari tabelnya. Migrasi yang membuatnya butuh `down` yang menghapusnya, dan `kiseri migration:fresh` menghapus sequence di schema saat ini setelah tabel-tabelnya: lihat [Migrasi](#migrations).

Kalau kamu mengisi baris dengan id tetap, mulai sequence setelahnya (`create sequence wizard_id start 100`), kalau tidak insert berikutnya mengambil id yang sudah ada.

## Yang tidak bisa dijalankan DuckDB {#limits}

Compiler menulis SQL default dan menolak apa yang ditolak parser DuckDB, dengan `Error::UnsupportedClause` dari `compile()`, sebelum ada SQL yang keluar dari prosesmu:

| Yang kamu tulis | Kenapa ditolak |
| --- | --- |
| `auto_increment()`, `generated_always_as_identity()`, `generated_by_default_as_identity()` | DuckDB tidak punya bentuk kolom itu: pakai [sequence](#sequence-key) |
| `stored()` pada generated column | DuckDB hanya punya generated column virtual |
| `on_delete` dan `on_update` dengan `cascade`, `set null`, atau `set default` | DuckDB menolaknya saat parse. `restrict` dan `no action` diterima |
| `insert or abort`, `or fail`, `or rollback` | DuckDB hanya menjalankan `or replace` dan `or ignore` |
| `for update`, `for share`, `for no key update`, `for key share`, `skip locked`, `no wait` | DuckDB tidak punya row lock |
| `between symmetric`, `on conflict on constraint`, `deferrable`, partial index | DuckDB tidak punya sintaksnya |
| `replace into`, `insert ignore`, `on duplicate key update`, `order by` dan `limit` pada `update` dan `delete`, `modify_column`, `add_index`, `unsigned`, `update` dan `delete` multi-tabel | Ini bentuk MySQL |

```text
DuckDB cannot run an auto-incrementing column
DuckDB cannot run `insert or abort`, `insert or fail`, and `insert or rollback`
DuckDB cannot run a row lock (`for update`, `for share`, `skip locked`, ...)
DuckDB cannot run `cascade`, `set null`, and `set default` on a foreign key
```

Referensi JSON ditulis dalam tanda kurung, `("profile"->'house') = $1`, karena DuckDB mengikat `->` lebih longgar dari `=` dan menolak bentuk telanjangnya.

Savepoint dan isolation level ditolak saat transaksi memintanya, bukan saat kompilasi. Lihat [Transaksi](#transactions).

`returning` dan `on conflict` berjalan. Satu perbedaan yang perlu diketahui: `on conflict .. do update` yang daftar `values`-nya memuat key yang sama dua kali menyimpan baris pertama dan tidak menimbulkan error, sedangkan Postgres menggagalkan statement-nya.

## Transaksi {#transactions}

Transaksi dimulai dengan `begin transaction`, dan dengan `begin transaction read only` untuk access mode hanya-baca. DuckDB punya dua hal yang tidak perlu dihindari driver Kiseri lainnya.

**Tanpa savepoint dan tanpa isolation level.** DuckDB tidak punya keduanya, dan parse error untuk `savepoint` menggagalkan transaksi yang sedang terbuka. Jadi `savepoint`, `rollback_to_savepoint`, dan `release_savepoint` gagal dengan `Error::UnsupportedClause` sebelum ada SQL, dan transaksi yang mengatur isolation level gagal dengan cara yang sama sebelum dimulai. Access mode berfungsi.

```text
this database cannot run a savepoint
this database cannot run an isolation level
```

**Statement yang gagal membatalkan transaksi.** DuckDB 2.0.1 membatalkan transaksi yang terbuka pada error apa pun (key duplikat, parse error, penulisan yang ditolak, interrupt), dan semua statement berikutnya gagal sampai transaksi berakhir. Lebih buruk lagi, `commit` pada transaksi yang sudah dibatalkan melakukan rollback dan melaporkan sukses. Driver mencatat kegagalannya, jadi `commit` mengembalikan `Error::TransactionAborted` alih-alih berbohong, dan `rollback` berfungsi dan mengakhiri transaksinya:

```rust
let trx = db.start_transaction().execute().await?;
let failed = trx
    .insert_into("wizard")
    .values([("first_name", "Lily".into()), ("last_name", "Potter".into())])
    .execute()
    .await;
assert!(failed.is_err());

// DuckDB refuses everything else until the transaction ends.
let next = trx.select_from("wizard").select_all().execute().await;
println!("{}", next.unwrap_err());

match trx.commit().await {
    Err(kiseri::Error::TransactionAborted) => println!("aborted"),
    other => println!("{other:?}"),
}
```

```text
database error: TransactionContext Error: Current transaction is aborted (please ROLLBACK)
aborted
```

Closure transaksi yang menelan error dan mengembalikan `Ok` juga mendapat `TransactionAborted`, dan bentuk closure melakukan rollback sendiri saat mengembalikan `Err`. Transaksi yang kamu drop sebelum berakhir di-rollback. Lihat [Transaksi](/guide/transactions).

DDL bersifat transaksional di DuckDB: `create table` atau `alter table` di dalam transaksi ikut di-rollback, jadi migrasi yang gagal tidak meninggalkan apa pun.

## Nilai {#values}

DuckDB punya banyak tipe, sedangkan `Value` hanya sedikit. Driver membaca setiap kolom menurut tipe yang diberikan DuckDB:

| Tipe DuckDB | Hasilnya | Catatan |
| --- | --- | --- |
| `BOOLEAN` | `Value::Bool` | |
| Integer semua lebar, bertanda dan tidak | `Value::I64` | `UBIGINT`, `HUGEINT`, atau `UHUGEINT` di luar rentang `i64` gagal dengan `Error::Decode` yang menyebut nama kolomnya. `sum` atas integer adalah `HUGEINT` dan terbaca kalau muat |
| `FLOAT`, `DOUBLE` | `Value::F64` | |
| `DECIMAL` | `Value::Text` | Semua digit, sebagai teks, karena `Value` tidak punya decimal |
| `VARCHAR`, `ENUM` | `Value::Text` | |
| `UUID` | `Value::Text` | `get::<Uuid>` mem-parse-nya (feature `uuid`) |
| `JSON` | `Value::Text` | `get::<serde_json::Value>` mem-parse-nya (feature `json`) |
| `BLOB` | `Value::Bytes` | |
| `DATE`, `TIME`, `TIMESTAMP`, `TIMESTAMPTZ` | Varian `jiff` | Butuh feature `jiff`, dan tanpanya gagal dengan error `Decode` yang menjelaskannya. `TIMESTAMPTZ` adalah instant (`Timestamp`) dan `TIMESTAMP` adalah date-time. Tanggal di luar rentang jiff, seperti `infinity`, gagal |
| `INTERVAL`, list, array, struct, map, union | Gagal dengan `Error::Decode` | Cast kolomnya ke `varchar` di query |

`Value::Json` dan `Value::Uuid` di-bind sebagai teks, dan DuckDB men-cast teksnya ke tipe kolom. Date, time, dan date-time di-bind sebagai nilai asli DuckDB dengan presisi mikrodetik (pecahan yang lebih halus dipotong), dan timestamp di-bind sebagai teks UTC, jadi zona waktu session tidak pernah mengubahnya.

## Error {#errors}

C API DuckDB menaruh setiap kegagalan constraint dalam satu kategori, dan crate `duckdb` membuang bahkan kategori itu untuk query yang gagal dan hanya menyimpan pesannya. Jadi `DatabaseError::code()` adalah `None`, `constraint()` adalah `None`, dan driver membaca jenis error dari teks pesannya:

| Pesan | Jenis |
| --- | --- |
| `Constraint Error: Duplicate key .. violates primary key constraint` atau `.. violates unique constraint` | `UniqueViolation` |
| `Constraint Error: NOT NULL constraint failed: wizard."first_name"` | `NotNullViolation`, dengan tabel dari pesan |
| `Constraint Error: CHECK constraint failed on table "wizard" ..` | `CheckViolation`, dengan tabelnya |
| `Constraint Error: Violates foreign key constraint ..` | `ForeignKeyViolation` |
| `INTERRUPT Error: Interrupted!` | `Error::Cancelled` |
| Selain itu | `Other` |

Test mengunci kata-kata persis DuckDB 2.0.1. Upgrade DuckDB yang mengubah kata-kata pesan terbaca sebagai `Other` sampai driver mempelajarinya.

DuckDB mengutip key baris yang gagal dalam pesan key duplikat dan foreign key. Driver mengganti key yang dikutip dengan `(key hidden)`, jadi nilai yang tersimpan tidak pernah sampai ke baris log atau halaman error:

```text
database error: Constraint Error: Duplicate key (key hidden) violates unique constraint.
```

Pesan lain adalah pesan DuckDB sendiri dan bisa mengutip nilai: error konversi menyebut teks yang gagal dikonversi. Jangan tampilkan error database mentah ke penggunamu.

## Pembatalan dan streaming {#cancellation}

Saat future atau stream sebuah query di-drop di tengah jalan, `CancelQuery` dan `KillSession` sama-sama memanggil `interrupt` DuckDB sampai statement berhenti, dan menjaga koneksi tetap sibuk selama itu (DuckDB tidak punya session untuk di-kill). `IgnoreQuery` membiarkan statement selesai. Interrupt di dalam transaksi membatalkan transaksinya, seperti error lain. Lihat [Pembatalan](/guide/operations/cancellation).

Stream membaca hasil DuckDB satu chunk demi satu chunk saat kamu menariknya, jadi hasil yang besar tidak menumpuk utuh di memori.

## Pengaman di driver {#guards}

- **Satu statement per teks.** Crate `duckdb` menjalankan setiap statement dalam sebuah teks, jadi statement kedua akan berjalan tanpa terlihat. Driver memindai teksnya lebih dulu, sebelum ada yang sampai ke DuckDB, dan gagal dengan `Error::Driver` (`Multiple statements provided`) kalau menemukan satu setelah `;` pertama. Pemindai mengenal `'`, `"`, dan backtick sebagai kutipan, `--` dan `/* */` sebagai komentar, dan tidak lebih. Ia tidak memahami string dengan dollar-quote: teks yang memuat pembuka `$tag$` menolak `;` apa pun sebelum akhir teks, jadi `select $$a;b$$` ditolak padahal itu satu statement. Tulis literal seperti itu sebagai string bertanda kutip. Teks yang ditolak tidak pernah membatalkan transaksi yang terbuka. Setiap statement yang dikompilasi Kiseri adalah satu statement, jadi hanya `sql::raw` yang bisa kena pengaman ini.
- **Extension mati.** Driver mematikan autoinstall dan autoload extension DuckDB, jadi query tidak pernah mengunduh atau memuat extension dan tidak pernah menyentuh jaringan. Extension `json` dan fungsi inti sudah built in.
- **Statement yang mengembalikan satu kolom bernama `Count` dibaca sebagai hitungan.** DuckDB menjawab `insert`, `update`, `delete`, dan DDL dengan satu kolom `BIGINT` bernama `Count`, dan driver membaca nilainya sebagai jumlah baris yang berubah. Statement mentah yang memilih satu kolom bernama `Count` terlihat sama, jadi driver melaporkan hitungan tanpa baris untuknya. `select` yang dibangun dengan builder tetap mempertahankan barisnya. Beri alias lain pada kolom itu di statement mentah.

## Migrasi {#migrations}

Migrasi berjalan dalam transaksi, seperti di Postgres: DDL bersifat transaksional di DuckDB, jadi migrasi yang gagal di tengah tidak meninggalkan apa pun. Sequence adalah satu hal yang perlu diperhatikan. Migrasi yang membuat key dengan `create sequence` butuh `down` yang menghapus tabelnya lalu sequence-nya, kalau tidak `up` berikutnya gagal karena sequence-nya sudah ada.

`kiseri migration:fresh` menghapus view, lalu tabel dalam beberapa putaran (DuckDB menghapus satu objek per statement dan menolak tabel yang disebut foreign key tabel lain, bahkan dengan `cascade`), lalu sequence di schema saat ini, jadi ia bisa dijalankan berulang kali. Postgres membiarkan sequence-nya, dan DuckDB tidak bisa, karena default key menyebut satu.

## Perintah `kiseri` {#cli}

`kiseri-cli` menjangkau DuckDB lewat feature `duckdb`, yang **mati secara default**. Arsip rilis, formula Homebrew, dan image Docker tidak menyertakannya, karena engine menambah menit pada build dan puluhan megabyte pada binary. Bangun sendiri dengan feature itu:

```sh
cargo install kiseri-cli --features duckdb
```

Bentuk URL-nya sama dengan SQLite, dengan `duckdb:` sebagai scheme: `duckdb:hogwarts.duckdb`, `duckdb://hogwarts.duckdb`, `duckdb:///var/lib/hogwarts.duckdb`, dan `duckdb::memory:`. Path relatif diselesaikan terhadap direktori config. Lihat [Konfigurasi](/guide/cli/configuration#the-database-url).

- `database:create` membuka file lewat driver, karena file kosong bukan database DuckDB, dan gagal kalau filenya sudah ada.
- `database:drop` menghapus file dan `.wal`-nya, setelah membaca magic `DUCK` di header file, jadi path yang salah tidak pernah menghapus file lain. Ia **membiarkan direktori `<file>.tmp`** tempat DuckDB menumpahkan sort dan join besar, kalau ada. Hapus sendiri.
- `migration:fresh` menghapus sequence juga: lihat [Migrasi](#migrations).
- `schema:generate` menulis setiap kolom DuckDB sebagai `kiseri::Value`.

## Batasan yang diketahui {#known-limits}

- **Satu file, satu proses, satu koneksi.** Tidak ada pool, dan tidak ada cara menulis file yang sama dari dua proses.
- **Tanpa savepoint, tanpa isolation level, tanpa auto-increment, tanpa row lock.** Compiler atau transaksi menolaknya: lihat [Yang tidak bisa dijalankan DuckDB](#limits).
- **Jenis error datang dari teks pesan.** `code()` adalah `None`.
- **Tanpa Arrow, tanpa Appender, dan tanpa extension** di API Kiseri. Hanya fungsi inti dan `json` yang built in: `parquet`, `httpfs`, dan extension lain tidak tersedia.
- **Build-nya berat:** sekitar tiga menit dengan cache dingin, dan binary yang besar.
- **Windows belum diuji.**
