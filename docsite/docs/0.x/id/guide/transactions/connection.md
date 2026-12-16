---
title: Satu koneksi tanpa transaksi
description: Pin satu koneksi dengan method connection agar query berbagi state sesi tanpa transaksi.
---

# Satu koneksi tanpa transaksi

:::warning Belum dirilis
Transaksi sudah berjalan di repositori untuk SQLite dan Postgres. Belum ada yang dirilis, dan nama serta signature bisa berubah sebelum v0.1.0. Lihat [Instalasi](/guide/installation#try-the-library).
:::

Snippet memakai tabel `wizard` dan `owl` serta `db` dari [persiapan di ikhtisar](/guide/transactions), dan berjalan di dalam `async fn` yang mengembalikan `kiseri::Result<()>`.

`connection` menjalankan closure di satu koneksi dan mengembalikannya setelah selesai. Query berbagi sesi, jadi perintah `set`, tabel sementara, atau advisory lock tetap terlihat oleh query berikutnya, dan query berjalan satu per satu:

```rust
let rows = db
    .connection(async |conn| conn.select_from("owl").select(["name"]).execute().await)
    .await?;
println!("{} owls", rows.len());
```

```text
2 owls
```
