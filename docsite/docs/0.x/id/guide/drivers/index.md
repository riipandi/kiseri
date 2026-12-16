---
title: Driver database
description: Apa yang dilakukan driver Kiseri, database mana yang punya driver, dan cara memakai dialect tanpa drivernya.
---

# Driver database

Driver menjalankan SQL yang dikompilasi sebuah dialect. Ia membuka koneksi ke database, mengirim setiap query beserta parameter yang di-bind, dan mengubah balasannya menjadi row dan jumlah. Crate core, `kiseri`, mendefinisikan dua trait yang diimplementasikan driver dan tidak mengenal database mana pun secara nama; setiap database punya satu crate yang memuat dialect sekaligus drivernya.

Kamu membangun driver, memberikannya ke dialect (`SqliteDialect::new(driver)` atau `PostgresDialect::new(driver)`), dan memberikan dialect itu ke `Kiseri::new`. Untuk SQLite, `use kiseri_sqlite::{SqliteDialect, SqliteDriver};` adalah semua import yang kamu butuhkan.

| Database | Crate | Dibangun di atas | Status |
| --- | --- | --- | --- |
| SQLite | `kiseri-sqlite` | `rusqlite`, dengan SQLite yang dibundel | Jalan |
| Postgres | `kiseri-postgres` | `tokio-postgres`, di tokio atau smol atau runtime milikmu | Jalan |
| Turso (embedded) | `kiseri-turso` | `turso` | Direncanakan untuk v0.2.0: belum ada API |
| Turso Cloud (jarak jauh) | `kiseri-libsql` | `libsql` | Direncanakan untuk v0.2.0: belum ada API |

:::warning Belum dirilis
Kedua driver sudah berjalan di repositori. Belum ada yang dirilis, dan nama bisa berubah sebelum v0.1.0. Lihat [Instalasi](/guide/installation#try-the-library).
:::

## Di bagian ini

| Halaman | Baca ini kalau |
| --- | --- |
| [Driver resmi](/guide/drivers/official) | Kamu ingin memilih driver, atau membandingkan driver yang disertakan Kiseri |
| [SQLite](/guide/drivers/official/sqlite) | Kamu membuka file atau database in-memory, dan ingin tahu bagaimana nilai disimpan |
| [Postgres](/guide/drivers/official/postgres) | Kamu terhubung ke server, memilih runtime dan pengaturan pool, atau mengaktifkan TLS |
| [Turso](/guide/drivers/official/turso) dan [libSQL](/guide/drivers/official/libsql) | Kamu penasaran kapan keduanya tiba |
| [Membuat driver sendiri](/guide/drivers/building) | Kamu menulis driver dan dialect untuk database yang belum punya |

## Pemakaian compile-only tanpa driver {#compile-only-use-without-the-driver}

Driver adalah feature Cargo default `driver` pada `kiseri-sqlite` dan `kiseri-postgres`. Dengan `default-features = false`, crate hanya berisi dialect: ia mengompilasi SQL lewat `SqliteDialect::compile_only()` atau `PostgresDialect::compile_only()` dan tidak membangun `rusqlite` (library C) maupun `tokio-postgres` beserta pool-nya. Pakai ini ketika kamu hanya butuh teks SQL, atau ketika kamu menulis driver sendiri untuk database yang sama.

```toml
[dependencies]
kiseri = { path = "../kiseri/crates/kiseri" }
kiseri-postgres = { path = "../kiseri/crates/kiseri-postgres", default-features = false }
```

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());
let query = db.select_from("wizard").select_all().and_where("house_id", "=", 1).compile()?;
assert_eq!(query.sql, r#"select * from "wizard" where "house_id" = $1"#);
```

Feature `json`, `uuid`, dan `jiff` bekerja dengan atau tanpa `driver`.

Driver buatanmu sendiri untuk database yang sama dimulai dari crate dialect-saja yang sama: lihat [Membuat driver sendiri](/guide/drivers/building).
