---
title: Saat transaksi di-drop
description: "Apa yang terjadi ketika transaksi atau future-nya di-drop: rollback, query yang dibatalkan, instance luar, dan stream yang menahan koneksi."
---

# Saat transaksi di-drop

Snippet memakai tabel `wizard` dan `owl` serta `db` dari [persiapan di ikhtisar](/guide/transactions), dan berjalan di dalam `async fn` yang mengembalikan `kiseri::Result<()>`.

Destructor tidak bisa await, jadi transaksi yang di-drop di-rollback oleh driver, di latar belakang, sebelum koneksinya dipakai lagi.

- **`ControlledTransaction` yang di-drop sebelum `commit` atau `rollback` akan di-rollback.** Rollback terjadi sebelum koneksinya dipakai lagi. Ini berlaku bahkan kalau builder yang dibuat dari transaksi itu masih ada. Di Postgres, rollback berjalan sebagai task di `Runtime` milik driver. Di MySQL, task di runtime tokio tempat driver dibangun me-reset koneksi, yang me-rollback transaksi, sebelum pool menyerahkannya lagi. Runtime yang tidak bisa menjalankannya (misalnya `TokioRuntime` yang dibuat dan di-drop di luar runtime tokio) menutup koneksi sebagai gantinya, dan server yang melakukan rollback. Task yang macet ditutup setelah 30 detik, dan koneksinya tidak pernah dipakai ulang.
- **Men-drop future dari `transaction().execute(..)` juga melakukan rollback.**
- **Query yang future-nya di-drop di tengah jalan menggugurkan transaksi.** Koneksi ikut hilang bersama query itu, karena tidak ada yang tahu dalam keadaan apa koneksi itu. Query berikutnya mengembalikan `Error::TransactionAborted`. Lihat [Pembatalan](/guide/operations/cancellation).
- **Builder atau stream yang hidup lebih lama dari transaksinya** mengembalikan `Error::TransactionCommitted` atau `Error::TransactionAborted` ketika dijalankan.

```rust
{
    let trx = db.start_transaction().execute().await?;
    trx.insert_into("owl").values([("name", "Crookshanks".into())]).execute_result().await?;
}
let crookshanks = db.select_from("owl").select(["name"]).and_where("name", "=", "Crookshanks").execute().await?;
println!("{} rows named Crookshanks", crookshanks.len());
```

```text
0 rows named Crookshanks
```

## Instance luar di dalam transaksi {#the-outer-instance-inside-a-transaction}

`db` di dalam closure `transaction` tetap instance luar, bukan transaksinya. Akibatnya bergantung pada driver:

- SQLite dan DuckDB hanya punya satu koneksi. Query luar menunggu koneksi itu, dan mengembalikan `Error::ConnectionBusy` setelah acquire timeout driver (default 5 detik), bukan menunggu selamanya.
- Postgres, MySQL, dan SQL Server mengambil koneksi lain dari pool. Query itu berjalan di luar transaksi, jadi hanya melihat data yang sudah di-commit.

Pakai `trx` untuk apa pun yang menjadi bagian dari transaksi.

## Stream menahan koneksi {#streams-hold-the-connection}

[Stream](/guide/running-queries/streams) menahan koneksi transaksi sampai selesai atau di-drop, dan query lain dalam transaksi menunggunya. Selesaikan atau drop stream sebelum menjalankan query berikutnya. Stream yang berakhir karena error database melepas koneksi saat kamu membacanya sampai `None`. Begitu juga stream yang berhenti pada row yang tidak bisa didekode `stream_as`: poll itu lebih dulu membaca sisa hasil lalu membuangnya. Men-drop salah satu stream tepat setelah error-nya, tanpa poll terakhir itu, membatalkan query dan membatalkan transaksi. `commit` dan `rollback` juga menunggu query yang sedang berjalan, jadi meng-await `commit` selagi masih memegang stream akan menunggu selamanya.

```rust
use futures_util::StreamExt;

db.insert_into("owl").values([("name", "Errol".into())]).execute_result().await?;
let count = db
    .transaction().execute(async |trx| {
        let mut names = trx.select_from("owl").select(["name"]).stream(100);
        let mut count = 0;
        while let Some(row) = names.next().await {
            row?;
            count += 1;
        }
        drop(names);
        trx.delete_from("owl").and_where("name", "=", "Errol").execute_result().await?;
        Ok::<_, Error>(count)
    })
    .await?;
println!("{count} owls streamed, then one deleted");
```

```text
3 owls streamed, then one deleted
```
