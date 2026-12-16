---
title: Menjalankan query
description: "Jalankan query di SQLite atau Postgres: koneksi, tabel yang dipakai contoh, dan halaman untuk method execute, membaca row, FromRow, dan stream."
---

# Menjalankan query

:::warning Belum dirilis
Menjalankan query sudah berjalan di repositori untuk SQLite dan Postgres. Belum ada yang dirilis: crate di crates.io (0.0.0) belum punya API, jadi kamu perlu [checkout lokal](/guide/installation#try-the-library). Nama dan signature bisa berubah sebelum v0.1.0.
:::

Builder yang kamu `compile()` menghasilkan teks SQL. Builder yang sama, pada instance yang memegang driver, menjalankan query-nya. Bagian ini membahas method execute, membaca row, `#[derive(FromRow)]`, dan stream. [Transaksi](/guide/transactions), [driver](/guide/drivers), [error](/guide/operations/errors), dan [pembatalan](/guide/operations/cancellation) punya halamannya sendiri.

Snippet di bagian ini berjalan di dalam `async fn` yang mengembalikan `kiseri::Result<()>`. Driver SQLite tidak butuh runtime async; driver Postgres berjalan di runtime yang kamu berikan ([Driver Postgres](/guide/drivers/official/postgres)).

| Halaman | Baca ini kalau |
| --- | --- |
| [Method execute](/guide/running-queries/execute) | Kamu memilih antara `execute`, `execute_take_first`, `execute_as`, `execute_result`, dan `stream`, atau membaca berapa row yang diubah sebuah write |
| [Membaca row](/guide/running-queries/rows) | Kamu membaca kolom lewat nama atau posisi, dan ingin tahu setiap tipe dikonversi menjadi apa |
| [Decode row ke struct](/guide/running-queries/from-row) | Kamu men-derive `FromRow` dan memetakan kolom ke field, beserta atributnya |
| [Stream](/guide/running-queries/streams) | Sebuah hasil terlalu besar untuk ditampung di memori |

## Koneksi

Dialect menerima driver, dan `Kiseri::new` menerima dialect. `Kiseri` murah di-clone dan bisa dibagi antar thread.

```rust
use kiseri::Kiseri;
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

let driver = SqliteDriver::in_memory()?;
let db = Kiseri::new(SqliteDialect::new(driver.clone()));
```

Untuk Postgres, bangun instance dari `PostgresDriver::connect(url)` dan `PostgresDialect::new` dengan cara yang sama: lihat [Driver Postgres](/guide/drivers/official/postgres).

## Schema untuk dijalankan {#a-schema-to-run-against}

Contoh-contoh memakai dua tabel berikut. Buat dengan [schema builder](/guide/schema), sebuah [migration](/guide/migrations), atau tool bawaan databasemu (`sqlite3`, `psql`):

```sql
create table house (id integer primary key, name text not null unique);
create table wizard (
  id integer primary key,
  first_name text not null,
  last_name text not null,
  house_id integer references house (id),
  wand text
);
```

Untuk menjalankan statement seperti ini dari Rust, misalnya untuk menyiapkan database test, serahkan ke driver:

```rust
use kiseri::driver::Driver;
use kiseri::operation_node::{RawNode, RootNode};
use kiseri::{CompiledQuery, QueryId};

async fn run_statement(driver: &impl Driver, sql: &'static str) -> kiseri::Result<()> {
    let query = CompiledQuery {
        sql: sql.to_owned(),
        parameters: Vec::new(),
        query: RootNode::Raw(RawNode::new(sql, Vec::new())),
        query_id: QueryId::new(),
    };
    let mut connection = driver.acquire_connection().await?;
    connection.execute_query(&query).await?;
    driver.release_connection(connection).await
}

run_statement(&driver, "create table house (id integer primary key, name text not null unique)").await?;
run_statement(
    &driver,
    "create table wizard (id integer primary key, first_name text not null, last_name text not null, house_id integer references house (id), wand text)",
)
.await?;
```

## Tanpa driver

Dialect yang dibuat dengan `compile_only()` tidak punya driver. Ia mengompilasi query, dan menjalankannya mengembalikan `Error::NoDriver`:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());
let error = db.select_from("wizard").select_all().execute().await.unwrap_err();
println!("{error}");
```

```text
the dialect has no driver; it can compile queries but not run them
```

## Selanjutnya

- [Transaksi dan koneksi](/guide/transactions) untuk beberapa query yang berhasil atau gagal bersama.
- [Error](/guide/operations/errors) untuk varian `Error` dan cara mencocokkan kegagalan database.
