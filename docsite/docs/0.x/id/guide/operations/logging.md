---
title: Logging query
description: Catat setiap query yang berjalan sebagai event tracing, lengkap dengan SQL, durasi, jumlah row, dan hasilnya, dan aktifkan nilai parameter hanya saat kamu membutuhkannya.
---

# Logging query

:::warning Belum dirilis
Logging query sudah jalan di repositori. Belum ada yang dirilis, dan nama bisa berubah sebelum v0.1.0. Lihat [Instalasi](/guide/installation#try-the-library).
:::

Kiseri bisa menulis satu event [`tracing`](https://docs.rs/tracing) untuk setiap query yang dijalankannya. Fitur ini mati secara default: build tanpanya tidak punya dependency `tracing` dan tidak punya kode logging.

## Menyalakannya

Aktifkan feature `tracing` di `kiseri` (checkout lokal, lihat [Instalasi](/guide/installation)), dan tambahkan subscriber pilihanmu. Contoh ini memakai `tracing-subscriber`:

```toml
[dependencies]
kiseri = { path = "../kiseri/crates/kiseri", features = ["tracing"] }
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
```

Crate driver tidak butuh feature apa pun: event berasal dari `kiseri` sendiri, jadi tampilannya sama di SQLite dan Postgres.

Event memakai target `kiseri::query`. Query yang berhasil dicatat di level `DEBUG` dan yang gagal di `ERROR`, jadi filter pada target dan level menentukan apa yang kamu lihat. Potongan kode di halaman ini berjalan di dalam `async fn` yang mengembalikan `kiseri::Result<()>`, terhadap tabel `house` dari [Menjalankan query](/guide/running-queries#a-schema-to-run-against):

```rust
use kiseri::Kiseri;
use kiseri_sqlite::{SqliteDialect, SqliteDriver};
use tracing_subscriber::EnvFilter;

// No timestamps or colors, so the output below is easy to read.
tracing_subscriber::fmt()
    .with_env_filter(EnvFilter::new("kiseri::query=debug"))
    .with_ansi(false)
    .without_time()
    .init();

let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory()?));

db.insert_into("house")
    .values([("name", "Gryffindor".into())])
    .execute()
    .await?;
db.select_from("house")
    .select(["name"])
    .and_where("name", "=", "Gryffindor")
    .execute()
    .await?;

// The same name twice breaks the unique constraint, which logs at ERROR.
let again = db
    .insert_into("house")
    .values([("name", "Gryffindor".into())])
    .execute()
    .await;
assert!(again.is_err());
```

Hasilnya satu baris per query:

```text
DEBUG kiseri::query: sql="insert into \"house\" (\"name\") values (?)" duration_ms=0.107959 rows=0 affected_rows=1 query_id=2 outcome="ok"
DEBUG kiseri::query: sql="select \"name\" from \"house\" where \"name\" = ?" duration_ms=0.141666 rows=1 query_id=3 outcome="ok"
ERROR kiseri::query: sql="insert into \"house\" (\"name\") values (?)" duration_ms=0.057334 rows=0 query_id=4 outcome="unique_violation"
```

## Isi sebuah event

| Field | Isinya |
| --- | --- |
| `sql` | Teks SQL, dengan placeholder-nya. Nilai tidak ada di dalamnya |
| `duration_ms` | Berapa lama driver menjalankan query, dalam milidetik. Tidak termasuk waktu menunggu koneksi |
| `rows` | Jumlah row yang dikembalikan query |
| `affected_rows` | Jumlah row yang diubah sebuah write, atau tanpa field kalau driver tidak bisa mengetahuinya |
| `query_id` | Angka yang mengidentifikasi query di process ini |
| `outcome` | `ok`, atau jenis error-nya (lihat di bawah) |
| `parameters` | Nilai yang di-bind, hanya ketika kamu memintanya (lihat di bawah) |

`outcome` adalah salah satu dari `ok`, `unique_violation`, `foreign_key_violation`, `not_null_violation`, `check_violation`, `database_error` (error database lainnya), `cancelled` (database membatalkan query, atau kamu men-drop [stream](/guide/running-queries/streams) sebelum selesai), `connection_busy`, `transaction_aborted`, `transaction_committed`, `driver_error`, atau `error` (yang lainnya, seperti row yang gagal di-decode). Query yang tidak bisa dikompilasi tidak pernah sampai ke database, jadi tidak punya event. Nilai-nilai ini sesuai dengan varian [`Error`](/guide/operations/errors).

Pesan error tidak pernah dicatat. Database bisa mengulang nilai dari statement yang gagal di dalam pesannya, dan pesan itu satu-satunya tempat nilai tersebut bisa bocor ke log yang tidak kamu maksudkan untuk menampungnya.

## Stream {#streams}

Sebuah [stream](/guide/running-queries/streams) mengeluarkan satu event, ketika ia selesai atau gagal, dengan row dari seluruh pembacaan. Durasinya mencakup waktu yang dipakai kodemu di antara chunk.

Stream yang kamu drop sebelum selesai juga mengeluarkan satu event, dengan `outcome="cancelled"` di `DEBUG` (kamu yang memilih berhenti, jadi tidak ada yang gagal), row yang sudah diberikan driver sampai saat itu, dan waktu sampai drop. Contoh ini membaca satu chunk berisi dua row dari tabel berisi tiga row lalu men-drop stream-nya (`StreamExt` berasal dari `futures-util`, seperti di [halaman stream](/guide/running-queries/streams)):

```rust
use futures_util::StreamExt;

let mut rows = db.select_from("wizard").select(["first_name"]).order_by("id").stream(2);
let first = rows.next().await;
drop(rows);
```

```text
DEBUG kiseri::query: sql="select \"first_name\" from \"wizard\" order by \"id\"" duration_ms=0.156375 rows=2 query_id=3 outcome="cancelled"
```

`rows` menghitung chunk utuh, karena driver menyerahkan satu chunk sekaligus: men-drop stream ini setelah row pertama tetap melaporkan dua. Stream yang sudah gagal melaporkan error-nya, bahkan kalau kamu men-drop-nya sebelum mengambil error itu.

## Nilai parameter

Nilai yang di-bind bisa berisi data pribadi, jadi mereka tidak masuk log kecuali kamu memintanya. `log_parameters(true)` mengembalikan instance yang menambahkan field `parameters`, ditulis sebagai bentuk `Debug` dari daftarnya:

```rust
let db = db.log_parameters(true);

db.select_from("house")
    .select(["name"])
    .and_where("name", "=", "Gryffindor")
    .execute()
    .await?;
```

```text
DEBUG kiseri::query: sql="select \"name\" from \"house\" where \"name\" = ?" duration_ms=0.042709 rows=1 query_id=5 outcome="ok" parameters="[Text(\"Gryffindor\")]"
```

Pengaturan ini milik instance tempat ia dipasang dan apa pun yang kamu buat darinya: builder, transaksi, dan stream-nya. Clone yang kamu buat sebelumnya tetap memakai pengaturan lama.

## Yang tidak dicatat

- `begin`, `commit`, dan `rollback` sebuah [transaksi](/guide/transactions). Perintah savepoint berjalan sebagai query, jadi ia dicatat.
- Kegagalan mendapatkan koneksi, seperti `ConnectionBusy`. Event butuh query yang sudah berjalan.
- Stream yang kamu drop sebelum poll pertama, karena ia belum memulai query.
- Query yang kamu batalkan dengan men-drop future-nya. Lihat [Pembatalan](/guide/operations/cancellation).
