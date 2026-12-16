---
title: Membaca row
description: Baca kolom sebuah row lewat nama atau posisi, dan tipe Rust apa saja yang bisa dijadikan tujuan konversi setiap jenis kolom.
---

# Membaca row

:::warning Belum dirilis
Menjalankan query sudah berjalan di repositori untuk SQLite dan Postgres. Belum ada yang dirilis, dan nama serta signature bisa berubah sebelum v0.1.0. Lihat [Instalasi](/guide/installation#try-the-library).
:::

Snippet memakai tabel `house` dan `wizard` serta `db` dari [ikhtisar](/guide/running-queries); `run_statement` adalah helper dari [Schema untuk dijalankan](/guide/running-queries#a-schema-to-run-against). Semuanya berjalan di dalam `async fn` yang mengembalikan `kiseri::Result<()>`.

`Row` menyimpan nama kolom dan nilai dari satu row hasil. `Row::get::<T>` membaca kolom lewat nama atau posisi:

```rust
db.insert_into("wizard")
    .values(vec![
        vec![("first_name", "Harry".into()), ("last_name", "Potter".into()), ("house_id", 1.into()), ("wand", "Holly".into())],
        vec![("first_name", "Hermione".into()), ("last_name", "Granger".into()), ("house_id", 1.into())],
        vec![("first_name", "Draco".into()), ("last_name", "Malfoy".into()), ("house_id", 2.into())],
    ])
    .execute_result()
    .await?;

let rows = db
    .select_from("wizard")
    .select(["first_name", "wand"])
    .and_where("house_id", "=", 1)
    .order_by("first_name")
    .execute()
    .await?;
for row in &rows {
    let first_name: String = row.get("first_name")?;
    let wand: Option<String> = row.get("wand")?;
    println!("{first_name}: {wand:?}");
}
println!("{}", rows[0].get::<String>(0)?);
```

```text
Harry: Some("Holly")
Hermione: None
Harry
```

Untuk membaca row pertama saja, pakai `execute_take_first`, yang memberi `None` untuk hasil kosong, atau `execute_take_first_or_throw`, yang memberi error:

```rust
let draco = db
    .select_from("wizard")
    .select(["first_name"])
    .and_where("last_name", "=", "Malfoy")
    .execute_take_first()
    .await?;
println!("{:?}", draco.map(|row| row.get::<String>("first_name")));

let nobody = db
    .select_from("wizard")
    .select(["first_name"])
    .and_where("last_name", "=", "Riddle")
    .execute_take_first()
    .await?;
println!("{nobody:?}");

let error = db
    .select_from("wizard")
    .select(["first_name"])
    .and_where("last_name", "=", "Riddle")
    .execute_take_first_or_throw()
    .await
    .unwrap_err();
println!("{error}");
```

```text
Some(Ok("Draco"))
None
the query returned no row
```

## Kolom dikonversi menjadi apa

`get` mengonversi `Value` kolom ke tipe yang kamu sebut. Tipe berikut bisa dipakai tanpa feature: `bool`, `i8` sampai `i64`, `isize`, `u8` sampai `u64`, `usize`, `f64`, `String`, `Vec<u8>`, `Option<T>`, dan `Value` sendiri. Dengan feature `json`, `uuid`, dan `jiff` aktif, `serde_json::Value`, `uuid::Uuid`, serta tipe tanggal, waktu, dan timestamp dari `jiff` juga bisa dipakai.

- Integer memeriksa rentangnya: membaca `3000000000` sebagai `i32` gagal, bukan berputar.
- `null` hanya terbaca sebagai `Option<T>` (menjadi `None`) atau sebagai `Value`. Tipe lain gagal.
- `bool` juga membaca integer `0` dan `1`, karena SQLite menyimpan boolean sebagai integer.
- Float dan integer tidak saling dikonversi.
- JSON, tanggal, waktu, timestamp, dan UUID juga terbaca dari teks atau byte yang dipakai SQLite untuk menyimpannya ([lihat driver SQLite](/guide/drivers/official/sqlite#how-sqlite-stores-values)).

Kolom yang tidak ada di row adalah `Error::ColumnNotFound`. Nilai yang tidak cocok dengan tipenya adalah `Error::Decode`, dan pesannya menyebut kolom beserta kedua tipe, tidak pernah nilainya:

```rust
let row = db
    .select_from("wizard")
    .select(["first_name", "house_id"])
    .and_where("last_name", "=", "Potter")
    .execute_take_first_or_throw()
    .await?;
println!("{}", row.get::<String>("middle_name").unwrap_err());
println!("{}", row.get::<String>("house_id").unwrap_err());
println!("{}", row.get::<u8>("house_id")?);
println!("{:?}", row.columns());
println!("{:?}", row.values());
```

```text
no column `middle_name` in the row
cannot decode column `house_id`: expected text, found integer
1
["first_name", "house_id"]
[Text("Harry"), I64(1)]
```

Kalau dua kolom punya nama yang sama, yang pertama yang dipakai.
