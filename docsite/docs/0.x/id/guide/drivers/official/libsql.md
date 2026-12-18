---
title: libSQL (direncanakan)
description: "Dukungan libSQL yang direncanakan di Kiseri: akan seperti apa, dan sudah sampai mana."
---

# libSQL (direncanakan)

:::warning Direncanakan untuk v0.2.0
Driver-nya sudah ditulis dan diuji di repositori, tetapi crate-nya belum dipublikasikan, jadi kamu belum bisa menambahkannya dari crates.io.
:::

Database libSQL jarak jauh (`libsql-server` atau Turso Cloud), lewat crate `kiseri-libsql` di atas `libsql`. Crate ini memakai dialect SQLite dari `kiseri-sqlite` tanpa drivernya dan menambahkan driver untuk client `libsql`.

## Versi yang didukung {#supported-versions}

Tidak ada versi minimum yang ditetapkan. `kiseri-libsql` bergantung pada `libsql` di versi persis `0.10.0`, dan driver hanya diuji pada versi itu dan `libsql-server` yang baru. Versi server tidak dipersyaratkan maupun dicek. Versinya akan dicantumkan di sini, dan di [tabel versi yang didukung](/guide/limitations#supported-database-versions), ketika crate-nya dipublikasikan.

Sampai saat itu, [Batasan](/guide/limitations) mencantumkan artinya bagimu. Kalau kamu butuh driver untuk database atau library client lain sekarang, [Membuat driver sendiri](/guide/drivers/building) menunjukkan cara menulisnya.
