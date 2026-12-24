---
title: Transaksi dalam closure
description: "Jalankan query dalam transaksi dengan transaction().execute: Ok melakukan commit, Err melakukan rollback, dan pemanggilan mengembalikan nilai closure."
---

# Transaksi dalam closure

Snippet memakai tabel `wizard` dan `owl` serta `db` dari [persiapan di ikhtisar](/guide/transactions), dan berjalan di dalam `async fn` yang mengembalikan `kiseri::Result<()>`.

`transaction()` mengembalikan builder, dan `execute`-nya menerima async closure. Ia memulai transaksi, menjalankan closure dengan handle ke transaksi itu, lalu mengakhirinya untukmu: `Ok` melakukan commit dan `Err` melakukan rollback. Pemanggilan mengembalikan nilai atau error dari closure.

```rust
let id = db
    .transaction().execute(async |trx| {
        let harry = trx
            .insert_into("wizard")
            .values([("first_name", "Harry".into()), ("last_name", "Potter".into())])
            .returning("id")
            .execute_take_first_or_throw()
            .await?;
        let id: i64 = harry.get("id")?;
        trx.insert_into("owl")
            .values([("name", "Hedwig".into()), ("wizard_id", id.into())])
            .execute_result()
            .await?;
        Ok::<_, Error>(id)
    })
    .await?;
println!("wizard {id} has an owl");
```

```text
wizard 1 has an owl
```

`trx` memulai query seperti `db`: `trx.select_from(..)`, `trx.insert_into(..)`, dan seterusnya, dan semuanya berjalan di koneksi milik transaksi. Tipe error closure harus mengimplementasikan `From<kiseri::Error>`, sehingga `?` bisa dipakai pada setiap panggilan Kiseri. Closure butuh Rust 1.85 atau lebih baru, dan Kiseri sendiri butuh 1.90. Ketika closure berakhir dengan `Ok(..)`, Rust tidak bisa menyimpulkan tipe error-nya, jadi tulis anotasinya, seperti `Ok::<_, Error>(id)` di atas.

Kegagalan me-rollback semuanya. Insert kedua melanggar unique constraint pada `owl.name`, sehingga yang pertama ikut dibatalkan:

```rust
let result = db
    .transaction().execute(async |trx| {
        trx.insert_into("owl").values([("name", "Errol".into())]).execute_result().await?;
        trx.insert_into("owl").values([("name", "Errol".into())]).execute_result().await?;
        Ok::<_, Error>(())
    })
    .await;
println!("{}", result.unwrap_err());
let errol = db.select_from("owl").select(["name"]).and_where("name", "=", "Errol").execute().await?;
println!("{} rows named Errol", errol.len());
```

```text
database error: UNIQUE constraint failed: owl.name (code 2067)
0 rows named Errol
```

Tipe error milikmu sendiri bisa dipakai selama bisa dikonversi dari `kiseri::Error`. Mengembalikannya melakukan rollback:

```rust
#[derive(Debug)]
enum SortingError {
    Database(Error),
    TooBrave,
}

impl From<Error> for SortingError {
    fn from(error: Error) -> Self {
        Self::Database(error)
    }
}

let result: Result<(), SortingError> = db
    .transaction().execute(async |trx| {
        trx.insert_into("owl").values([("name", "Pigwidgeon".into())]).execute_result().await?;
        Err(SortingError::TooBrave)
    })
    .await;
println!("{result:?}");
```

```text
Err(TooBrave)
```

Error saat memulai atau melakukan commit transaksi dikonversi ke tipe error closure dengan cara yang sama.

## Isolation level dan access mode {#isolation-level-and-access-mode}

Atur keduanya pada builder sebelum `execute`. `set_isolation_level` menerima `IsolationLevel` dan `set_access_mode` menerima `AccessMode`; [Isolation level dan access mode](/guide/transactions/manual#isolation-level-and-access-mode-postgres-mysql-and-sql-server) mencantumkan nilainya dan apa yang dilakukan setiap database terhadapnya. Snippet ini berjalan di Postgres dengan tabel `house` berisi empat row:

```rust
use kiseri::{AccessMode, IsolationLevel};

let houses = db
    .transaction()
    .set_isolation_level(IsolationLevel::Serializable)
    .set_access_mode(AccessMode::ReadOnly)
    .execute(async |trx| trx.select_from("house").select_all().execute().await)
    .await?;
println!("{} houses", houses.len());

let result = db
    .transaction()
    .set_access_mode(AccessMode::ReadOnly)
    .execute(async |trx| {
        trx.insert_into("house")
            .values([("id", 5.into()), ("name", "Beauxbatons".into())])
            .execute_result()
            .await?;
        Ok::<_, Error>(())
    })
    .await;
println!("{}", result.unwrap_err());
```

```text
4 houses
database error: ERROR: cannot execute INSERT in a read-only transaction
```

SQLite mengabaikan kedua pengaturan, jadi transaksi read-only di SQLite tetap menerima write. MySQL menerapkan keduanya, seperti Postgres. DuckDB menerapkan access mode dan menolak isolation level: lihat [transaksi DuckDB](/guide/drivers/official/duckdb#transactions). SQL Server menerapkan isolation level dan mengabaikan access mode, karena ia tidak punya transaksi read only: lihat [transaksi SQL Server](/guide/drivers/official/mssql#transactions). ClickHouse tidak punya transaksi, jadi memulainya gagal di sana: lihat [ClickHouse](/guide/drivers/official/clickhouse#transactions).
