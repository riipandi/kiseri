---
title: libSQL (direncanakan)
description: "Dukungan libSQL yang direncanakan di Kiseri: akan seperti apa, dan sudah sampai mana."
---

# libSQL (direncanakan)

:::warning Direncanakan untuk v0.2.0
Belum ada API di crate-nya, jadi tidak ada yang bisa dipakai di sini.
:::

Database Turso Cloud jarak jauh, lewat crate `kiseri-libsql` di atas `libsql`. Seperti Turso, crate ini akan memakai dialect SQLite dari `kiseri-sqlite` dengan `default-features = false` dan menambahkan driver untuk client `libsql`.

## Versi yang didukung {#supported-versions}

Tidak ada versi minimum yang ditetapkan, dan tidak ada yang diuji. `kiseri-libsql` belum bergantung pada `libsql`, dan versi server tidak dipersyaratkan maupun dicek untuk database Turso Cloud jarak jauh. Versinya akan dicantumkan di sini, dan di [tabel versi yang didukung](/guide/limitations#supported-database-versions), ketika driver sudah punya API.

Sampai saat itu, [Batasan](/guide/limitations) mencantumkan artinya bagimu. Kalau kamu butuh driver untuk database atau library client lain sekarang, [Membuat driver sendiri](/guide/drivers/building) menunjukkan cara menulisnya.
