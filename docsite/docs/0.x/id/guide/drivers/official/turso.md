---
title: Turso (direncanakan)
description: "Dukungan Turso yang direncanakan di Kiseri: akan seperti apa, dan sudah sampai mana."
---

# Turso (direncanakan)

:::warning Direncanakan untuk v0.2.0
Driver-nya sudah ditulis dan diuji di repositori, tetapi crate-nya belum dipublikasikan, jadi kamu belum bisa menambahkannya dari crates.io.
:::

Database Turso embedded (tulis ulang SQLite dalam Rust oleh Turso), lewat crate `kiseri-turso` di atas `turso`. Crate ini memakai dialect SQLite dari `kiseri-sqlite` tanpa drivernya: bangun crate itu dengan `default-features = false` dan kamu mendapat compiler, adapter, dan introspector SQLite tanpa library C. `kiseri-turso` menambahkan driver-nya.

## Versi yang didukung {#supported-versions}

Tidak ada versi minimum yang ditetapkan. `kiseri-turso` bergantung pada `turso` di pre-release persis `0.9.0-pre.10`, versi pertama yang bisa menginterupsi statement yang sedang berjalan, dan driver hanya diuji pada versi itu. Versinya akan dicantumkan di sini, dan di [tabel versi yang didukung](/guide/limitations#supported-database-versions), ketika crate-nya dipublikasikan.

Sampai saat itu, [Batasan](/guide/limitations) mencantumkan artinya bagimu. Kalau kamu butuh driver untuk database atau library client lain sekarang, [Membuat driver sendiri](/guide/drivers/building) menunjukkan cara menulisnya.
