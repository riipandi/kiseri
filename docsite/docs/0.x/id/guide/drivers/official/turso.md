---
title: Turso (direncanakan)
description: "Dukungan Turso yang direncanakan di Kiseri: akan seperti apa, dan sudah sampai mana."
---

# Turso (direncanakan)

:::warning Direncanakan untuk v0.2.0
Belum ada API di crate-nya, jadi tidak ada yang bisa dipakai di sini.
:::

Database Turso embedded (tulis ulang SQLite dalam Rust oleh Turso), lewat crate `kiseri-turso` di atas `turso`. Crate ini akan memakai dialect SQLite dari `kiseri-sqlite` tanpa drivernya: bangun crate itu dengan `default-features = false` dan kamu mendapat compiler, adapter, dan introspector SQLite tanpa library C. `kiseri-turso` menambahkan driver-nya.

## Versi yang didukung {#supported-versions}

Tidak ada versi minimum yang ditetapkan, dan tidak ada yang diuji. `kiseri-turso` belum bergantung pada `turso`, jadi belum ada versi engine yang dipilih. Versinya akan dicantumkan di sini, dan di [tabel versi yang didukung](/guide/limitations#supported-database-versions), ketika driver sudah punya API.

Sampai saat itu, [Batasan](/guide/limitations) mencantumkan artinya bagimu. Kalau kamu butuh driver untuk database atau library client lain sekarang, [Membuat driver sendiri](/guide/drivers/building) menunjukkan cara menulisnya.
