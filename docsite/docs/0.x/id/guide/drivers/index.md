---
title: Driver database
description: Apa yang dilakukan driver Kiseri, database mana yang punya driver, dan cara memakai dialect tanpa drivernya.
---

# Driver database

Driver menjalankan SQL yang dikompilasi sebuah dialect. Ia membuka koneksi ke database, mengirim setiap query beserta parameter yang di-bind, dan mengubah balasannya menjadi row dan jumlah. Crate core, `kiseri`, mendefinisikan dua trait yang diimplementasikan driver dan tidak mengenal database mana pun secara nama; setiap database punya satu crate yang memuat dialect sekaligus drivernya.

Kamu membangun driver, memberikannya ke dialect (`SqliteDialect::new(driver)`, `PostgresDialect::new(driver)`, `MysqlDialect::new(driver)`, `MssqlDialect::new(driver)`, `DuckdbDialect::new(driver)`, `ClickhouseDialect::new(driver)`, atau `LibsqlDialect::new(driver)`), dan memberikan dialect itu ke `Kiseri::new`. Untuk SQLite, `use kiseri_sqlite::{SqliteDialect, SqliteDriver};` adalah semua import yang kamu butuhkan.

| Database | Crate | Dibangun di atas | Status |
| --- | --- | --- | --- |
| SQLite | `kiseri-sqlite` | `rusqlite`, dengan SQLite yang dibundel | Jalan |
| Postgres | `kiseri-postgres` | `tokio-postgres`, di tokio atau smol atau runtime milikmu | Jalan |
| Turso (embedded) | `kiseri-turso` | `turso`, tulis ulang SQLite dalam Rust | Jalan |
| libSQL (jarak jauh) | `kiseri-libsql` | `libsql`, lewat HTTP, di tokio | Jalan |
| MySQL | `kiseri-mysql` | `mysql_async`, di tokio | Jalan |
| MariaDB | `kiseri-mysql` | `mysql_async`, di tokio, dipakai bersama MySQL | Jalan |
| DuckDB | `kiseri-duckdb` | `duckdb`, dengan DuckDB bawaan, di thread sendiri | Jalan |
| SQL Server | `kiseri-mssql` | `tiberius`, di tokio | Jalan |
| ClickHouse | `kiseri-clickhouse` | `clickhouse`, lewat HTTP, di tokio | Jalan |

## Di bagian ini

| Halaman | Baca ini kalau |
| --- | --- |
| [Driver resmi](/guide/drivers/official) | Kamu ingin memilih driver, atau membandingkan driver yang disertakan Kiseri |
| [SQLite](/guide/drivers/official/sqlite) | Kamu membuka file atau database in-memory, dan ingin tahu bagaimana nilai disimpan |
| [Postgres](/guide/drivers/official/postgres) | Kamu terhubung ke server, memilih runtime dan pengaturan pool, atau mengaktifkan TLS |
| [Turso](/guide/drivers/official/turso) | Kamu membuka file Turso embedded, dan ingin enkripsi, MVCC, atau sinkronisasi dengan Turso Cloud |
| [libSQL](/guide/drivers/official/libsql) | Kamu terhubung ke `libsql-server` atau Turso Cloud, dan ingin tahu soal pool, timeout, dan TLS |
| [MySQL](/guide/drivers/official/mysql) | Kamu terhubung ke server MySQL, dan ingin tahu soal pool, TLS, pengaturan session, dan apa yang tidak bisa dijalankan MySQL |
| [MariaDB](/guide/drivers/official/mariadb) | Kamu terhubung ke server MariaDB, dan ingin tahu soal `returning`-nya, apa yang ditolaknya, dan perbedaan error-nya |
| [DuckDB](/guide/drivers/official/duckdb) | Kamu membuka file DuckDB atau database in-memory, dan ingin tahu soal key dari sequence, satu koneksi, dan apa yang tidak bisa dijalankan DuckDB |
| [SQL Server](/guide/drivers/official/mssql) | Kamu terhubung ke SQL Server, dan ingin tahu soal pool, TLS, `output`, paginasi, dan apa yang tidak bisa dijalankan T-SQL |
| [ClickHouse](/guide/drivers/official/clickhouse) | Kamu terhubung ke ClickHouse, dan ingin tahu soal engine, insert besar, update sebagai mutation, setting yang dikirim driver, dan apa yang tidak bisa dijalankan ClickHouse |
| [Membuat driver sendiri](/guide/drivers/building) | Kamu menulis driver dan dialect untuk database yang belum punya |

## Pemakaian compile-only tanpa driver {#compile-only-use-without-the-driver}

Driver adalah feature Cargo default `driver` pada `kiseri-sqlite`, `kiseri-postgres`, `kiseri-mysql`, `kiseri-mssql`, `kiseri-duckdb`, dan `kiseri-clickhouse`. Dengan `default-features = false`, crate hanya berisi dialect: ia mengompilasi SQL lewat `SqliteDialect::compile_only()`, `PostgresDialect::compile_only()`, `MysqlDialect::compile_only()`, `MssqlDialect::compile_only()`, `DuckdbDialect::compile_only()`, atau `ClickhouseDialect::compile_only()`, dan tidak membangun `rusqlite` (library C), `tokio-postgres` beserta pool-nya, `mysql_async`, `tiberius` beserta TLS-nya (library C), maupun DuckDB (engine C++). Pakai ini ketika kamu hanya butuh teks SQL, atau ketika kamu menulis driver sendiri untuk database yang sama.

```toml
[dependencies]
kiseri = "0.8"
kiseri-postgres = { version = "0.8", default-features = false }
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
