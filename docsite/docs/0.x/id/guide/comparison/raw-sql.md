---
title: Kiseri dan SQL tulis tangan
description: Perbandingan Kiseri dengan string SQL tulis tangan di atas rusqlite dan tokio-postgres, berdampingan pada query yang sama, dan kapan SQL tulis tangan menjadi pilihan yang lebih baik.
---

# Kiseri dan SQL tulis tangan

Alternatif paling sederhana dari query builder adalah tanpa builder: kamu menulis string SQL dan menjalankannya di driver database, `rusqlite` untuk SQLite atau `tokio-postgres` untuk Postgres. Driver SQLite dan Postgres milik Kiseri berjalan di atas dua crate yang sama, jadi halaman ini membandingkan lapisan yang ditambahkan Kiseri di atasnya. [Ikhtisar](/guide/comparison/) membahas pilihan lainnya.

Sisi Kiseri menggambarkan v0.11.0. Dicek terhadap `rusqlite` 0.44.0 dan `tokio-postgres` 0.7.19, versi yang ada di lockfile Kiseri, pada 2026-12-14 (lihat [Sumber](#sources)). Setiap snippet di halaman ini sudah dikompilasi dan dijalankan terhadap database SQLite in-memory dan server Postgres 18, dan snippet Kiseri dijalankan lagi terhadap v0.2.0 pada 2026-12-18. Apa pun tentang kedua crate itu yang tidak dikonfirmasi oleh dokumentasi atau source-nya dibuang.

## Satu query, ditulis dua cara

Contohnya adalah pencarian dengan dua filter opsional: asrama dan tahun minimum. Query berjalan di tabel berikut dan diurutkan berdasarkan nama belakang:

```sql
create table wizard (
  id integer primary key,
  first_name text not null,
  last_name text not null,
  house text not null,
  year integer not null
);
```

### Tulis tangan di SQLite

SQL bertambah panjang seiring filter masuk, dan setiap nilai dimasukkan ke daftar parameter, tidak pernah ke teks. `where 1 = 1` membuat setiap filter bisa diawali `and`:

```rust
use rusqlite::{Connection, params_from_iter, types::Value};

fn search(
    conn: &Connection,
    house: Option<&str>,
    min_year: Option<i64>,
) -> rusqlite::Result<Vec<(String, String)>> {
    let mut sql = String::from("select first_name, last_name from wizard where 1 = 1");
    let mut params: Vec<Value> = Vec::new();
    if let Some(house) = house {
        sql.push_str(" and house = ?");
        params.push(house.to_owned().into());
    }
    if let Some(min_year) = min_year {
        sql.push_str(" and year >= ?");
        params.push(min_year.into());
    }
    sql.push_str(" order by last_name");

    let mut statement = conn.prepare(&sql)?;
    statement
        .query_map(params_from_iter(params), |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect()
}
```

### Tulis tangan di Postgres

Postgres menomori placeholder-nya, jadi kode menghitung parameter saat memasukkannya. `tokio-postgres` menerima parameter sebagai slice `&(dyn ToSql + Sync)`, dan setiap tipe Rust harus cocok dengan tipe kolom. `year` bertipe `integer`, jadi tahun minimum di sini adalah `i32`. Memakai `i64` gagal dengan `error serializing parameter 0`:

```rust
use tokio_postgres::types::ToSql;

async fn search(
    client: &tokio_postgres::Client,
    house: Option<&str>,
    min_year: Option<i32>,
) -> Result<Vec<(String, String)>, tokio_postgres::Error> {
    let mut sql = String::from("select first_name, last_name from wizard where true");
    let mut params: Vec<&(dyn ToSql + Sync)> = Vec::new();
    if let Some(house) = &house {
        params.push(house);
        sql.push_str(&format!(" and house = ${}", params.len()));
    }
    if let Some(min_year) = &min_year {
        params.push(min_year);
        sql.push_str(&format!(" and year >= ${}", params.len()));
    }
    sql.push_str(" order by last_name");

    let rows = client.query(&sql, &params).await?;
    Ok(rows.iter().map(|row| (row.get(0), row.get(1))).collect())
}
```

### Dengan Kiseri

Satu fungsi melayani kedua database. `Kiseri` memegang dialect, dan dialect yang menentukan placeholder serta quoting. Setiap `and_where` menambahkan kondisi `and` ([kenapa namanya begitu](/guide/query-builder#why-and_where)), dan nilainya di-bind:

```rust
use kiseri::{FromRow, Kiseri};

#[derive(Debug, FromRow)]
struct Wizard {
    first_name: String,
    last_name: String,
}

async fn search(
    db: &Kiseri,
    house: Option<&str>,
    min_year: Option<i64>,
) -> kiseri::Result<Vec<Wizard>> {
    let mut query = db
        .select_from("wizard")
        .select(["first_name", "last_name"])
        .order_by("last_name");
    if let Some(house) = house {
        query = query.and_where("house", "=", house);
    }
    if let Some(min_year) = min_year {
        query = query.and_where("year", ">=", min_year);
    }
    query.execute_as::<Wizard>().await
}
```

Struct-nya butuh feature `macros` dari `kiseri` untuk `#[derive(FromRow)]`. Tanpa itu, `execute` mengembalikan row dan kamu membaca setiap kolom dengan `row.get::<T>("name")`.

Dengan asrama `Gryffindor` dan tahun minimum 5, query dikompilasi menjadi berikut di setiap dialect, dan nilainya dikirim terpisah dari teks:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;
use kiseri_sqlite::SqliteDialect;

fn show_sql() -> kiseri::Result<()> {
    for db in [
        Kiseri::new(SqliteDialect::compile_only()),
        Kiseri::new(PostgresDialect::compile_only()),
    ] {
        let query = db
            .select_from("wizard")
            .select(["first_name", "last_name"])
            .and_where("house", "=", "Gryffindor")
            .and_where("year", ">=", 5)
            .order_by("last_name")
            .compile()?;
        println!("{} {:?}", query.sql, query.parameters);
    }
    Ok(())
}
```

```text
select "first_name", "last_name" from "wizard" where "house" = ? and "year" >= ? order by "last_name" [Text("Gryffindor"), I64(5)]
select "first_name", "last_name" from "wizard" where "house" = $1 and "year" >= $2 order by "last_name" [Text("Gryffindor"), I64(5)]
```

Dijalankan di tabel berisi lima murid Hogwarts, ketiga versi mengembalikan Hermione Granger dan Harry Potter untuk dua filter itu.

## Nilai dan query dinamis

Kedua cara sama-sama meng-bind nilai, dan tidak ada yang menempelkannya ke SQL. Bedanya ada pada siapa yang menjaga aturan itu.

- **Tulis tangan**: kamu hanya menambahkan potongan SQL yang tetap ke string dan memasukkan setiap nilai ke daftar parameter. Kesalahan yang merusaknya adalah `format!` dengan sebuah nilai, dan tidak ada yang mencegahnya: `String` adalah argumen SQL yang valid. Nama tidak bisa menjadi placeholder, jadi kolom untuk pengurutan yang diambil dari input pengguna perlu dicek terhadap kolom yang kamu izinkan.
- **Dengan Kiseri**: `and_where` menerima nilai dan meng-bind-nya, dan nama di-quote. `sql::raw` hanya menerima string literal, jadi teks yang dibangun saat runtime tidak akan dikompilasi sampai kamu membungkusnya dengan `AssertSqlSafe`, yaitu janjimu bahwa teks itu tidak memuat apa pun dari pengguna. Nama yang di-quote tetap bisa memilih kolom yang tidak ingin kamu buka, jadi periksa juga nama dari pengguna di sini.

Menjaga jumlah placeholder tetap benar juga tugasmu kalau menulis tangan: `?` di SQLite bersifat posisional, dan `$1`, `$2` di Postgres harus cocok dengan urutan nilai yang kamu masukkan.

## Membaca row

- **`rusqlite`**: `row.get(0)?` mengembalikan `Result`, dan membaca lewat indeks atau nama kolom.
- **`tokio-postgres`**: `row.get` panic kalau indeks di luar batas atau nilainya tidak bisa dikonversi ke tipe itu. `try_get` mengembalikan `Result`.
- **Kiseri**: `row.get::<T>("name")` mengembalikan `Result`, dan error-nya menyebut kolom beserta kedua tipe, tidak pernah nilainya. `#[derive(FromRow)]` dengan `execute_as` dan `stream_as` mengisi sebuah struct, dan struct-nya sama di kedua database.

Kalau menulis tangan, tipe row harus kamu tulis sekali per driver, karena row `rusqlite` dan row `tokio-postgres` adalah tipe yang berbeda.

## Transaksi

Di `rusqlite`, `Connection::transaction` butuh `&mut Connection` dan mengembalikan `Transaction`. Perilaku default-nya saat di-drop adalah rollback, jadi return lebih awal dengan `?` membatalkan pekerjaannya. Panggil `commit` untuk menyimpannya:

```rust
use rusqlite::Connection;

fn sort_owls(conn: &mut Connection) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    tx.execute("insert into owl (name) values (?1)", ["Hedwig"])?;
    tx.execute("insert into owl (name) values (?1)", ["Errol"])?;
    tx.commit()
}
```

`tokio-postgres` bekerja dengan cara yang sama lewat `client.transaction().await?` dan `tx.commit().await`, dan me-rollback transaksi saat di-drop tanpa commit. Ia juga butuh `&mut Client`.

Kiseri memakai closure. `Ok` melakukan commit, dan `Err` melakukan rollback, jadi tidak ada panggilan commit yang bisa terlupa:

```rust
use kiseri::{Error, Kiseri};

async fn sort_owls(db: &Kiseri) -> kiseri::Result<()> {
    db.transaction().execute(async |trx| {
        trx.insert_into("owl").values([("name", "Hedwig".into())]).execute_result().await?;
        trx.insert_into("owl").values([("name", "Errol".into())]).execute_result().await?;
        Ok::<_, Error>(())
    })
    .await
}
```

Kalau kamu ingin menentukan sendiri kapan commit atau rollback, Kiseri punya `start_transaction`, lengkap dengan savepoint dan isolation level: lihat [Transaksi](/guide/transactions).

## Migration

Baik `rusqlite` maupun `tokio-postgres` tidak punya fitur migration. Kalau menulis tangan, kamu menyimpan file SQL, mencatat mana yang sudah dijalankan, dan menulis runner-nya, atau menambahkan crate terpisah untuk itu.

Kiseri menyertakan migrator. Sebuah migration adalah file SQL dengan bagian `-- +kiseri-up` dan `-- +kiseri-down`, atau sebuah fungsi Rust. Migrator menerapkan migration baru secara berurutan, dan masing-masing berjalan di transaksinya sendiri dengan checksum. Ia bisa me-rollback batch terakhir, N terakhir, atau sampai migration tertentu. Tool command line `kiseri` menjalankan migration yang sama. Lihat [Migration](/guide/migrations) dan [perintah `kiseri`](/guide/cli).

## Portabilitas antara SQLite dan Postgres

| | Tulis tangan | Kiseri |
| --- | --- | --- |
| Placeholder | `?` di SQLite dan `$1` di Postgres, kamu yang menulis | Ditulis oleh dialect |
| Tipe parameter | Di-bind sebagai tipe Rust. `tokio-postgres` butuh tipe Rust yang cocok dengan tipe kolom | Satu tipe `Value`. Filter `i64` di atas berjalan terhadap kolom `integer` di kedua database |
| API driver | `rusqlite` sinkron dan `tokio-postgres` async, dengan tipe row, transaksi, dan error yang berbeda | Satu API async: `execute`, `transaction`, dan `Error`. Driver SQLite tidak butuh runtime; driver Postgres berjalan di tokio atau smol, atau di runtime yang kamu implementasikan |
| Memilih database | Saat kompilasi, lewat crate yang kamu panggil | Saat runtime: `Kiseri::new` menerima dialect, dan fungsi yang sama berjalan di kedua database di atas |
| SQL yang hanya dimiliki satu database | Tulis sesukamu | Builder mencakup apa yang dicakupnya. `sql::raw` memasukkan teks ke query apa adanya, dan membuat teks itu portabel adalah urusanmu |

Baris terakhir adalah batas portabilitas di kedua sisi. Kiseri mengubah placeholder dan quoting, dan tidak menerjemahkan SQL yang tidak dimiliki salah satu database.

## Yang dilepas dan yang didapat

Dengan memilih Kiseri daripada SQL tulis tangan, kamu melepas:

- Teks SQL di depan matamu. Query adalah method chain, dan kamu membaca SQL-nya dengan `compile()`.
- Jalur paling langsung ke driver. Fitur `rusqlite` atau `tokio-postgres` yang tidak diekspos Kiseri tidak terjangkau lewatnya.
- API yang stabil. Kiseri ada di v0.11.0, dan rilis di bawah 1.0 bisa mengubah nama dan signature. `rusqlite` dan `tokio-postgres` sudah dipublikasikan lebih lama.

Yang kamu dapat:

- Query dinamis yang tetap pendek, dengan nilai yang di-bind untukmu.
- Satu jalur kode untuk dua database, row yang di-decode ke struct, dan transaksi yang tidak bisa lupa commit.
- Migration, schema builder, dan CLI yang tidak dimiliki kedua crate driver.
- Query sebagai data: tree operation node yang bisa kamu periksa, disimpan di query yang sudah dikompilasi.

## Kapan SQL tulis tangan lebih baik

Pilih SQL tulis tangan kalau:

- Kamu punya sedikit query tetap dan satu database. Sebuah string dan beberapa placeholder `?` lebih singkat daripada builder, dan tidak ada yang dirakit saat runtime.
- Sebuah query sebagian besar berisi SQL khusus vendor. Statement panjang yang bergantung pada fitur satu database lebih enak dibaca sebagai SQL aslinya, dan `sql::raw` hanya tambalan untuk satu klausa.
- Kamu menginginkan fitur dan siklus hidup bawaan driver. `rusqlite` punya `prepare_cached`, dan `tokio-postgres` punya `Client::prepare`, jadi kamu memegang prepared statement sendiri.
- Kamu ingin dependency sesedikit mungkin, atau library yang sudah dirilis. SQL tulis tangan di atas dua crate itu tidak menambah apa pun di luar keduanya.
- Kamu sudah punya basis kode berisi string SQL. Memindahkannya ke builder adalah kerja yang belum tentu terbayar.

Pilih Kiseri kalau query dirakit saat runtime dari bagian-bagian opsional, kalau satu jalur kode harus berjalan di SQLite dan Postgres, atau kalau kamu ingin transaksi, migration, dan CLI yang datang bersama builder.

## Sumber {#sources}

Dicek pada 2026-12-14:

- `rusqlite` 0.44.0: [crates.io](https://crates.io/crates/rusqlite), [dokumentasinya](https://docs.rs/rusqlite/0.44.0/rusqlite/), dan source-nya untuk `Connection::transaction`, `DropBehavior`, `prepare_cached`, `params_from_iter`, dan `Row::get`.
- `tokio-postgres` 0.7.19: [crates.io](https://crates.io/crates/tokio-postgres), [dokumentasinya](https://docs.rs/tokio-postgres/0.7.19/tokio_postgres/), dan source-nya untuk `Client::transaction`, `Transaction`, `Client::prepare`, serta `Row::get` dan `Row::try_get`. Source kedua crate tidak punya fitur migration.
- Kegagalan parameter `i32` dan `i64` di Postgres direproduksi terhadap server Postgres 18.

Sisi Kiseri berasal dari repositori pada 2026-12-18: panduan [query builder](/guide/query-builder), [menjalankan query](/guide/running-queries), [transaksi](/guide/transactions), [migration](/guide/migrations), dan [driver](/guide/drivers), serta rencana proyek sendiri, yang tercantum di [roadmap](/guide/roadmap) dan bisa berubah sebelum apa pun dirilis.
