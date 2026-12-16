---
title: Driver SQLite
description: Buka file SQLite atau database in-memory, cara kerja koneksi tunggalnya, dan bagaimana nilai disimpan dan dibaca kembali.
---

# Driver SQLite

:::warning Belum dirilis
Driver SQLite sudah berjalan di repositori. Belum ada yang dirilis, dan nama bisa berubah sebelum v0.1.0. Lihat [Instalasi](/guide/installation#try-the-library).
:::

## Versi yang didukung {#supported-versions}

`SqliteDriver` berjalan di `rusqlite` dengan feature `bundled`, yang mengompilasi SQLite 3.55.0 ke dalam binary-mu. Kamu mendapat versi itu apa pun SQLite di sistemmu, dan itu satu-satunya versi yang diuji CI. Kiseri tidak menetapkan versi minimum, karena driver tidak pernah bertemu versi lain.

Versi minimum hanya penting ketika kamu mengambil compiler dari `kiseri-sqlite` dengan `default-features = false` dan menjalankan SQL-nya di SQLite lain. Kiseri tidak menguji itu. Berikut fakta rilis dari SQLite sendiri untuk apa yang ditulis compiler:

| Butuh | SQLite |
| --- | --- |
| `right join` dan `full join` | 3.39 |
| `->` dan `->>` dalam path JSON | 3.38 |
| `returning`, `materialized` dan `not materialized` di CTE, `drop column` | 3.35 |
| `update ... from` | 3.33 |
| Generated column | 3.31 |
| `filter (where ...)` pada aggregate | 3.30 |
| Window function (`over`), `rename column` | 3.25 |
| Upsert `on conflict` | 3.24 |

`SqliteDriver` membuka file atau database in-memory:

```rust
use std::time::Duration;

use kiseri::Kiseri;
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

let file = SqliteDriver::open("hogwarts.db")?;
let db = Kiseri::new(SqliteDialect::new(file));

let memory = SqliteDriver::in_memory()?.acquire_timeout(Duration::from_secs(1));
let scratch = Kiseri::new(SqliteDialect::new(memory));
```

| Constructor | Fungsinya |
| --- | --- |
| `SqliteDriver::open(path)` | Membuka file database di `path` dan membuatnya kalau belum ada |
| `SqliteDriver::in_memory()` | Membuka database in-memory privat. Ia hidup selama driver dan clone-nya |
| `.acquire_timeout(duration)` | Berapa lama pemanggil menunggu koneksi sebelum mendapat `Error::ConnectionBusy`. Default 5 detik; `Duration::MAX` menunggu selama jam bisa menghitung |

## Satu koneksi di thread sendiri {#one-connection-on-its-own-thread}

`rusqlite` bersifat sinkron, jadi driver menyimpan satu-satunya koneksinya di thread khusus (bernama `kiseri-sqlite`) dan mengirimkan perintah kepadanya. Future sebuah query menunggu balasan tanpa memblokir executor async-mu, dan crate ini tidak butuh runtime async: executor apa pun bisa dipakai, begitu juga `block_on` tulisan sendiri.

Koneksinya hanya satu, jadi pemanggil kedua menunggunya. Ketika acquire timeout lewat lebih dulu, pemanggil mendapat `Error::ConnectionBusy`. Koneksi bebas lagi begitu nilai yang memegangnya di-drop, termasuk future query yang dibatalkan di tengah jalan. Inilah sebabnya `Kiseri` luar yang dipakai [di dalam transaksi](/guide/transactions/dropped#the-outer-instance-inside-a-transaction) mengembalikan `ConnectionBusy` dan tidak menggantung.

Sebuah write mengembalikan `insert_id` (`last_insert_rowid`) dan jumlah row-nya (`changes`) di [ringkasan hasil](/guide/running-queries/execute#write-results). SQLite mengabaikan isolation level dan access mode transaksi.

## Bagaimana SQLite menyimpan nilai {#how-sqlite-stores-values}

SQLite punya lima storage class, jadi sebagian varian `Value` disimpan dalam bentuk yang kamu baca kembali sebagai varian lain. Membaca dengan `Row::get::<T>` membalikkannya:

| Yang kamu bind | SQLite menyimpan | Yang kamu dapat kembali sebagai |
| --- | --- | --- |
| `bool` | Integer `0` atau `1` | `Value::I64`. `get::<bool>` membaca `0` dan `1` |
| Integer | Integer | `Value::I64` |
| `f64` | Real | `Value::F64` |
| `String` | Text | `Value::Text` |
| `Vec<u8>` | Blob | `Value::Bytes` |
| `serde_json::Value` (`json`) | Text, dokumen JSON | `Value::Text`. `get::<serde_json::Value>` mem-parse-nya |
| `uuid::Uuid` (`uuid`) | Blob 16 byte | `Value::Bytes`. `get::<Uuid>` membaca 16 byte itu, atau UUID dalam bentuk teks |
| `jiff::civil::Date`, `Time`, `DateTime` (`jiff`) | Teks ISO 8601 | `Value::Text`. `get` mem-parse-nya |
| `jiff::Timestamp` (`jiff`) | Teks RFC 3339 dalam UTC | `Value::Text`. `get` mem-parse-nya |

```rust
use jiff::civil::date;
use kiseri::Kiseri;
use kiseri_sqlite::{SqliteDialect, SqliteDriver};
use serde_json::json;
use uuid::Uuid;

let driver = SqliteDriver::in_memory()?;
run_statement(
    &driver,
    "create table letter (id integer primary key, body text, owl blob, written_on text, delivered_at text, read integer)",
)
.await?;
let db = Kiseri::new(SqliteDialect::new(driver));

let owl = Uuid::parse_str("6f1b9c3e-2a4d-4c8e-9b1a-5d7e8f0a1b2c").unwrap();
let delivered_at: jiff::Timestamp = "1991-07-31T07:30:05Z".parse().unwrap();
db.insert_into("letter")
    .values([
        ("body", json!({"to": "Harry Potter", "from": "Hogwarts"}).into()),
        ("owl", owl.into()),
        ("written_on", date(1991, 7, 30).into()),
        ("delivered_at", delivered_at.into()),
        ("read", true.into()),
    ])
    .execute_result()
    .await?;

let redelivered_at: jiff::Timestamp = "1991-07-31T08:00:00Z".parse().unwrap();
db.update_table("letter")
    .set("delivered_at", redelivered_at)
    .and_where("owl", "=", owl)
    .execute_result()
    .await?;

let letter = db
    .select_from("letter")
    .select_all()
    .and_where("owl", "=", owl)
    .and_where("written_on", "<", date(1991, 8, 1))
    .execute_take_first_or_throw()
    .await?;
println!("{:?}", letter.values());
println!("{}", letter.get::<serde_json::Value>("body")?["to"]);
println!("{}", letter.get::<Uuid>("owl")?);
println!("{}", letter.get::<jiff::civil::Date>("written_on")?);
println!("{}", letter.get::<jiff::Timestamp>("delivered_at")?);
println!("{}", letter.get::<bool>("read")?);
```

```text
[I64(1), Text("{\"from\":\"Hogwarts\",\"to\":\"Harry Potter\"}"), Bytes([111, 27, 156, 62, 42, 77, 76, 142, 155, 26, 93, 126, 143, 10, 27, 44]), Text("1991-07-30"), Text("1991-07-31T08:00:00Z"), I64(1)]
"Harry Potter"
6f1b9c3e-2a4d-4c8e-9b1a-5d7e8f0a1b2c
1991-07-30
1991-07-31T08:00:00Z
true
```

Tipe dari feature itu juga bisa menjadi operand `and_where`, `having`, `set`, dan `sql::val`, seperti yang ditunjukkan update dan select di atas: `.and_where("owl", "=", owl)` meng-bind UUID sebagai parameter. `values` menerima `Value`, itulah sebabnya insert mengonversi dengan `.into()`.

Snippet ini butuh feature `json`, `uuid`, dan `jiff` pada `kiseri` dan `kiseri-sqlite`, ditambah crate `serde_json`, `uuid`, dan `jiff`. [Instalasi](/guide/installation#features) mencantumkan feature-nya. Tanpa sebuah feature, varian `Value` yang sesuai tidak ada.

## Pembatalan dan transaksi di SQLite

Transaksi dimulai dengan `begin` biasa. Ketika future atau stream sebuah query di-drop di tengah jalan, `CancelQuery` dan `KillSession` sama-sama menginterupsi statement (SQLite tidak punya sesi untuk dimatikan), dan `IgnoreQuery` membiarkannya selesai. SQLite me-rollback write yang diinterupsi, dan seluruh transaksi kalau write itu berjalan di dalamnya. Lihat [Pembatalan](/guide/operations/cancellation).
