---
title: Membuat driver sendiri
description: "Apa yang harus diimplementasikan untuk menjalankan Kiseri di database yang belum didukung: driver untuk koneksi, dialect untuk SQL-nya, dan conformance suite untuk memeriksa keduanya."
---

# Membuat driver sendiri

:::warning Belum dirilis
Trait di halaman-halaman ini sudah ada di repositori, dan crate SQLite dan Postgres dibangun di atasnya. Belum ada yang dirilis, jadi nama dan signature bisa berubah sebelum v0.1.0. Blok kode adalah sketsa, bukan driver yang sudah jadi: masing-masing mencantumkan apa yang perlu kamu isi.
:::

Kiseri berjalan di sebuah database lewat dua bagian yang kamu tulis untuknya, dan crate core tidak bergantung pada keduanya. **Driver** membuka koneksi dan menjalankan query yang sudah dikompilasi di atasnya. **Dialect** mengikat driver dengan SQL database itu: bagaimana placeholder dan identifier ditulis, fitur apa yang dimilikinya, dan cara membaca tabelnya. `Kiseri::new` menerima dialect dan meminta segala hal lain darinya.

| Bagian | Trait | Fungsinya | Halaman |
| --- | --- | --- | --- |
| Driver | `Driver`, `DatabaseConnection`, `QueryResult` (semuanya di `kiseri::driver`) | Membagikan koneksi, dan menjalankan satu `CompiledQuery` di sebuah koneksi: row, jumlah, stream, transaksi | [Kontrak driver](/guide/drivers/building/driver) |
| Dialect | `Dialect` (di `kiseri::dialect`), `QueryCompiler` atau `DefaultQueryCompiler` (di `kiseri::query_compiler`), `DialectAdapter`, `DatabaseIntrospector` (di `kiseri::introspection`) | Menulis SQL, menyatakan apa yang didukung database, dan membaca schema-nya | [Dialect](/guide/drivers/building/dialect) |
| Test | `Harness` dan `conformance_tests!` dari `kiseri-conformance` | Menjalankan perilaku yang dilewati setiap driver resmi | [Menguji driver](/guide/drivers/building/testing) |

## Bagaimana bagian-bagiannya bertemu

Sebuah query melewati empat langkah, dan setiap langkah adalah salah satu bagianmu:

1. Builder menghasilkan tree, dan compiler milik dialect mengubahnya menjadi `CompiledQuery`: teks SQL, `parameters` sesuai urutan placeholder, dan tree asalnya.
2. Executor meminta koneksi dari driver milik dialect dengan `acquire_connection`.
3. Ia memanggil `before_query`, lalu `execute_query` atau `stream_query`, dan menyerahkan `QueryResult` atau potongan-potongannya kepada pemanggil.
4. Ia mengembalikan koneksi dengan `release_connection`, atau, ketika pemanggil men-drop query sebelum selesai, menyerahkannya ke `abort_query`.

Core tidak pernah membuka socket dan tidak pernah memulai thread atau timer. Semua yang butuh dunia luar, termasuk timeout, menjadi urusan drivermu.

## Di mana kodenya ditaruh

Ikuti tata letak crate resmi: satu crate untuk database itu, dengan dialect yang selalu dibangun dan driver di balik feature Cargo default bernama `driver`. Pengguna yang mengatur `default-features = false` lalu mendapat dialect saja, yang dibutuhkan `compile_only()` dan dibangun tanpa library client-mu. Teruskan feature `json`, `uuid`, dan `jiff` ke feature `kiseri` yang bernama sama, karena feature itu menambahkan varian `Value`.

```toml
[dependencies]
kiseri = { path = "../kiseri/crates/kiseri" }

[features]
default = ["driver"]
driver = []
json = ["kiseri/json"]
uuid = ["kiseri/uuid"]
jiff = ["kiseri/jiff"]
```

Path `kiseri` adalah checkout repositori, karena [Instalasi](/guide/installation#try-the-library) menjelaskan kenapa belum ada yang dipublikasikan.

Kalau databasemu berbicara dengan SQL milik database yang sudah punya dialect, pakai ulang dialect itu: dialect SQLite tersedia tanpa drivernya justru karena alasan ini. Ambil compiler, adapter, dan introspector-nya, lalu tambahkan drivermu.
