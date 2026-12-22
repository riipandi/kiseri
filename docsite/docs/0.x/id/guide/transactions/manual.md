---
title: Transaksi yang kamu akhiri sendiri
description: Mulai transaksi dengan start_transaction dan akhiri dengan commit atau rollback, pakai savepoint, serta atur isolation level dan access mode.
---

# Transaksi yang kamu akhiri sendiri

Snippet memakai tabel `wizard` dan `owl` serta `db` dari [persiapan di ikhtisar](/guide/transactions), dan berjalan di dalam `async fn` yang mengembalikan `kiseri::Result<()>`.

`start_transaction` mengembalikan builder. Atur isolation level atau access mode kalau kamu menginginkannya, lalu `execute` untuk memulai. Kamu mendapat `ControlledTransaction` yang kamu commit atau rollback sendiri.

```rust
let trx = db.start_transaction().execute().await?;
trx.insert_into("owl").values([("name", "Pigwidgeon".into())]).execute_result().await?;
trx.savepoint("after_pigwidgeon").await?;
trx.insert_into("owl").values([("name", "Errol".into())]).execute_result().await?;
trx.rollback_to_savepoint("after_pigwidgeon").await?;
trx.release_savepoint("after_pigwidgeon").await?;
trx.commit().await?;

let owls = db.select_from("owl").select(["name"]).order_by("id").execute().await?;
println!("{:?}", owls.iter().map(|owl| owl.get::<String>("name")).collect::<Vec<_>>());
println!("committed: {}", trx.is_committed());
let error = trx.select_from("owl").select_all().execute().await.unwrap_err();
println!("{error}");
```

```text
[Ok("Hedwig"), Ok("Pigwidgeon")]
committed: true
the transaction is already committed
```

| Method | Fungsinya |
| --- | --- |
| `commit()` | Melakukan commit dan mengembalikan koneksi |
| `rollback()` | Melakukan rollback dan mengembalikan koneksi, bahkan ketika rollback-nya sendiri gagal |
| `savepoint(name)` | Membuat savepoint. Namanya di-quote sebagai identifier, jadi tidak bisa membawa SQL. DuckDB tidak punya savepoint, jadi di sana ini dan dua method di bawahnya gagal dengan `Error::UnsupportedClause` sebelum ada SQL. SQL Server menulis `save transaction`: lihat [Savepoint](/guide/drivers/official/mssql#savepoints) |
| `rollback_to_savepoint(name)` | Membatalkan apa yang terjadi setelah savepoint dan mempertahankan savepoint-nya |
| `release_savepoint(name)` | Membuang savepoint dan mempertahankan perubahan sejak saat itu |
| `is_committed()`, `is_rolled_back()` | Posisi transaksi. `is_rolled_back` juga bernilai true setelah database menggugurkannya |

Setelah `commit`, transaksi tidak menerima query lagi: query mengembalikan `Error::TransactionCommitted`. Setelah `rollback`, atau setelah database mengakhiri transaksi sendiri, query mengembalikan `Error::TransactionAborted`. Kalau database melakukan rollback ketika kamu memintanya commit, `commit` juga mengembalikan `Error::TransactionAborted`. Kegagalan commit lainnya membiarkan transaksi tetap aktif, sehingga kamu masih bisa me-rollback-nya.

## Isolation level dan access mode (Postgres, MySQL, dan SQL Server) {#isolation-level-and-access-mode-postgres-mysql-and-sql-server}

`set_isolation_level` menerima `IsolationLevel` (`ReadUncommitted`, `ReadCommitted`, `RepeatableRead`, `Serializable`, atau `Snapshot`), dan `set_access_mode` menerima `AccessMode` (`ReadOnly` atau `ReadWrite`). Di Postgres, keduanya memulai transaksi dengan `start transaction isolation level .. read only`. Di MySQL, driver mengirim `set transaction isolation level .., read only`, lalu `begin`. Keduanya tidak punya level `Snapshot`: Postgres menjawab dengan syntax error, dan driver MySQL menolaknya sebelum mengirim apa pun. Di SQL Server driver mengirim isolation level di setiap `begin` (read committed kalau kamu tidak mengaturnya) dan mengembalikannya sesudahnya, dan mengabaikan access mode. SQLite mengabaikan kedua pengaturan dan memulai transaksi biasa.

Snippet ini berjalan di Postgres. Ia membuat tabel `house` lebih dulu, dengan helper `run_statement` yang sama:

```rust
use kiseri_postgres::PostgresDialect;
use kiseri::{AccessMode, IsolationLevel, Kiseri};
use kiseri_postgres::PostgresDriver;

let driver = PostgresDriver::connect("postgres://hermione:crookshanks@db.example.com:5432/hogwarts")?;
run_statement(&driver, "create table house (id int4 primary key, name text not null unique)").await?;
let db = Kiseri::new(PostgresDialect::new(driver));

let trx = db
    .start_transaction()
    .set_isolation_level(IsolationLevel::Serializable)
    .set_access_mode(AccessMode::ReadOnly)
    .execute()
    .await?;
let houses = trx.select_from("house").select_all().execute().await?;
println!("{} houses", houses.len());
let error = trx
    .insert_into("house")
    .values([("id", 1.into()), ("name", "Ravenclaw".into())])
    .execute_result()
    .await
    .unwrap_err();
println!("{error}");
trx.rollback().await?;
```

```text
0 houses
database error: ERROR: cannot execute INSERT in a read-only transaction
```

Setelah sebuah statement gagal, Postgres menolak setiap perintah di transaksi itu sampai transaksi berakhir (SQLSTATE `25P02`), jadi lakukan rollback lalu mulai lagi. `is_rolled_back()` tetap false sampai kamu melakukannya, karena transaksi masih terbuka di server. Di MySQL, write yang sama gagal dengan error 1792 (`Cannot execute statement in a READ ONLY transaction`), dan transaksinya tetap bisa dipakai.
