---
title: libSQL (direncanakan)
description: "Dukungan libSQL yang direncanakan di Kiseri: akan seperti apa, dan sudah sampai mana."
---

# libSQL (direncanakan)

:::warning Direncanakan untuk v0.2.0
Driver-nya sudah ditulis dan diuji di repositori, tetapi crate-nya belum dipublikasikan, jadi kamu belum bisa menambahkannya dari crates.io.
:::

Database libSQL jarak jauh (`libsql-server` atau Turso Cloud), lewat crate `kiseri-libsql` di atas `libsql`. Crate ini memakai dialect SQLite dari `kiseri-sqlite` tanpa drivernya dan menambahkan driver untuk client `libsql`.

## Migrasi

Database jarak jauh punya pool koneksi, dan satu koneksi tidak menahan kunci untuk yang lain, jadi migrator menyimpan kuncinya di database itu sendiri. Ia membuat tabel `kiseri_migration_lock` dengan satu baris, mengambil kunci sebelum menjalankan, dan melepasnya sesudahnya. Migrator kedua pada database yang sama menunggu, mencoba setiap 100 milidetik, dan menyerah dengan lock timeout setelah satu jam.

Run yang mati, misalnya karena kamu menekan Ctrl-C, meninggalkan kuncinya. Run berikutnya mengambil alih kunci itu begitu umurnya satu jam. Untuk melepasnya lebih cepat, jalankan pernyataan ini di database:

```sql
update kiseri_migration_lock set locked_at = 0;
```

Satu migrasi yang berjalan lebih dari satu jam bisa kehilangan kuncinya ke run lain, jadi pecah migrasi seperti itu atau jalankan sendirian.

## Versi yang didukung {#supported-versions}

Tidak ada versi minimum yang ditetapkan. `kiseri-libsql` bergantung pada `libsql` di versi persis `0.10.0`, dan driver hanya diuji pada versi itu dan `libsql-server` yang baru. Versi server tidak dipersyaratkan maupun dicek. Versinya akan dicantumkan di sini, dan di [tabel versi yang didukung](/guide/limitations#supported-database-versions), ketika crate-nya dipublikasikan.

Sampai saat itu, [Batasan](/guide/limitations) mencantumkan artinya bagimu. Kalau kamu butuh driver untuk database atau library client lain sekarang, [Membuat driver sendiri](/guide/drivers/building) menunjukkan cara menulisnya.
