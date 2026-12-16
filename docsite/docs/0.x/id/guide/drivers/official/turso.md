---
title: Turso dan libSQL (direncanakan)
description: "Driver Turso dan libSQL yang direncanakan: crate apa yang akan dibuat, dibangun di atas apa, dan sudah sampai mana."
---

# Turso dan libSQL (direncanakan)

:::warning Direncanakan
Belum ada API untuk kedua driver ini, jadi tidak ada yang bisa dipakai di sini.
:::

| Database | Crate | Dibangun di atas | Status |
| --- | --- | --- | --- |
| Turso (embedded) | `kiseri-turso` | `turso` | Direncanakan untuk v0.2.0: belum ada API |
| Turso Cloud (jarak jauh) | `kiseri-libsql` | `libsql` | Direncanakan untuk v0.2.0: belum ada API |

Turso dan libSQL direncanakan untuk v0.2.0, setelah v0.1.0 merilis SQLite dan Postgres. Keduanya akan memakai dialect SQLite dari `kiseri-sqlite` tanpa drivernya: bangun crate itu dengan `default-features = false` dan kamu mendapat compiler, adapter, dan introspector SQLite tanpa library C. Crate baru menambahkan driver untuk library client-nya sendiri.

## Versi yang didukung {#supported-versions}

Tidak ada versi minimum yang ditetapkan, dan tidak ada yang diuji. `kiseri-turso` dan `kiseri-libsql` belum bergantung pada `turso` atau `libsql`, jadi belum ada versi engine yang dipilih. Untuk libSQL terhadap database Turso Cloud jarak jauh, versi server juga tidak dipersyaratkan maupun dicek. Versinya akan dicantumkan di sini, dan di [tabel versi yang didukung](/guide/limitations#supported-database-versions), ketika driver sudah punya API.

Sampai saat itu, [Batasan](/guide/limitations) mencantumkan artinya bagimu. Kalau kamu butuh driver untuk database atau library client lain sekarang, [Membuat driver sendiri](/guide/drivers/building) menunjukkan cara menulisnya.
