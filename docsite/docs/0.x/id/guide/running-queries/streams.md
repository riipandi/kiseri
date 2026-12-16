---
title: Stream
description: Baca hasil besar satu row per satu dengan stream dan stream_as, apa yang ditahan sebuah stream, dan apa yang terjadi saat stream di-drop.
---

# Stream {#streams}

:::warning Belum dirilis
Menjalankan query sudah berjalan di repositori untuk SQLite dan Postgres. Belum ada yang dirilis, dan nama serta signature bisa berubah sebelum v0.1.0. Lihat [Instalasi](/guide/installation#try-the-library).
:::

Snippet memakai tabel `house` dan `wizard` serta `db` dari [ikhtisar](/guide/running-queries); `run_statement` adalah helper dari [Schema untuk dijalankan](/guide/running-queries#a-schema-to-run-against). Semuanya berjalan di dalam `async fn` yang mengembalikan `kiseri::Result<()>`.

`stream(chunk_size)` menjalankan query dan menghasilkan row-nya satu per satu, bukan mengumpulkannya. `stream_as::<T>(chunk_size)` men-decode setiap row sebagai `T`. Keduanya mengembalikan `futures_core::Stream` berisi item `Result`. Tambahkan `futures-util` (atau crate apa pun yang punya `next` untuk stream) untuk membacanya:

```rust
use futures_util::StreamExt;
use kiseri::FromRow;

#[derive(Debug, FromRow)]
struct WizardName {
    first_name: String,
}

let mut rows = db.select_from("wizard").select(["first_name"]).order_by("id").stream(100);
while let Some(row) = rows.next().await {
    println!("{}", row?.get::<String>("first_name")?);
}

let mut names = db.select_from("wizard").select(["first_name"]).order_by("id").stream_as::<WizardName>(2);
while let Some(name) = names.next().await {
    println!("{:?}", name?);
}
```

```text
Harry
Hermione
Draco
WizardName { first_name: "Harry" }
WizardName { first_name: "Hermione" }
WizardName { first_name: "Draco" }
```

- `chunk_size` adalah jumlah row yang dibaca driver per round trip.
- Stream menahan satu koneksi sampai selesai atau kamu men-drop-nya, dan tidak meminjam builder. Di dalam [transaksi](/guide/transactions/dropped#streams-hold-the-connection), query lain dalam transaksi itu menunggu sampai stream selesai atau di-drop.
- Error mengakhiri stream setelah dihasilkan. Query yang tidak bisa dikompilasi menghasilkan error-nya sebagai satu-satunya item.
- Men-drop stream sebelum selesai membatalkan query sesuai [strategi pembatalan](/guide/operations/cancellation), dan dengan feature `tracing` [mencatatnya](/guide/operations/logging#streams) sebagai `cancelled`.
