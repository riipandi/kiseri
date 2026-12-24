---
title: Neon
description: Hubungkan Kiseri ke endpoint direct dan pooled milik database Neon, dengan TLS bawaan, dan jalankan migration di endpoint direct.
---

# Neon

Neon adalah Postgres yang di-hosting, jadi Kiseri tidak punya crate khusus untuknya: `kiseri-postgres` berjalan di Neon, dan feature `neon`-nya menyiapkan apa yang dibutuhkan host Neon. Isi lain halaman [driver Postgres](/guide/drivers/official/postgres) juga berlaku di sini.

## Instalasi {#install}

```toml title="Cargo.toml"
[dependencies]
kiseri = "0.9"
kiseri-postgres = { version = "0.9", features = ["neon"] }
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

Feature `neon` mati secara default. Feature ini mengaktifkan `tls` dan menambahkan connector di atas `rustls` dengan sertifikat root Mozilla, jadi kamu tidak perlu membawa connector sendiri.

## Terhubung {#connect}

Berikan connection string dari Neon apa adanya:

```rust
use kiseri::{Kiseri, sql};
use kiseri_postgres::{PostgresDialect, PostgresDriver};

let driver = PostgresDriver::connect(
    "postgres://hermione:crookshanks@ep-owl-pooler.eu-central-1.aws.neon.tech/hogwarts?sslmode=require&channel_binding=require",
)?;
let db = Kiseri::new(PostgresDialect::new(driver));
let rows = sql::raw("select 'Hedwig' as owl").execute(&db).await?;
println!("{}", rows[0].get::<String>("owl")?);
```

```text
Hedwig
```

Dengan feature ini aktif, driver mengenali host di bawah `neon.tech` dari namanya:

- **TLS selalu aktif.** Driver memeriksa sertifikat server terhadap root Mozilla dan nama host, apa pun isi `sslmode`, dan tidak pernah mengirim apa pun tanpa enkripsi. `channel_binding=require` bisa dipakai. Connector yang kamu berikan ke `tls` menggantikan connector bawaan.
- **Endpoint pooled mendapat [pengaturan pooler](/guide/drivers/official/postgres#transaction-pooler).** Endpoint ini adalah host yang bagian pertamanya berakhiran `-pooler`.

Database Neon di balik nama host milikmu sendiri tidak dikenali. Untuk itu, berikan [connector TLS](/guide/drivers/official/postgres#tls) ke builder, dan panggil `transaction_pooler(true)` untuk endpoint pooled.

## Endpoint mana yang dipakai {#endpoints}

| Endpoint | Host | Dipakai untuk |
| --- | --- | --- |
| Pooled | `ep-owl-pooler.eu-central-1.aws.neon.tech` | Aplikasi dengan banyak koneksi, atau banyak proses berumur pendek |
| Direct | `ep-owl.eu-central-1.aws.neon.tech` | Migration, dan pekerjaan yang menyimpan state di session: tabel sementara, `set`, atau advisory lock |

Endpoint pooled adalah PgBouncer dalam transaction mode, yang menyerahkan koneksi server ke client lain setelah setiap transaksi. [Di belakang transaction pooler](/guide/drivers/official/postgres#transaction-pooler) menjelaskan apa yang berubah untuk query, pembatalan, dan perubahan schema.

## Migration {#migrations}

Jalankan migration di endpoint direct. Migrator memegang lock di session database-nya, sedangkan koneksi pooled tidak punya session sendiri:

```rust
use kiseri::Kiseri;
use kiseri::migration::{Migration, Migrator};
use kiseri_postgres::{PostgresDialect, PostgresDriver};

let direct = PostgresDriver::connect(
    "postgres://hermione:crookshanks@ep-owl.eu-central-1.aws.neon.tech/hogwarts?sslmode=require&channel_binding=require",
)?;
let db = Kiseri::new(PostgresDialect::new(direct));
let owl = Migration::sql(
    "00000001_create_owl_table.sql",
    "-- +kiseri-up\ncreate table owl (id int4 primary key, name text not null);\n",
);
let applied = Migrator::new(&db, [owl]).migrate_to_latest().await?;
println!("{} migration ran", applied.len());
```

```text
1 migration ran
```

Di endpoint pooled, setiap operasi `Migrator` selain `status` gagal dengan `MigrationError::NoSession` sebelum terhubung. Perintah `kiseri` juga menolak URL pooled, dan `migration:fresh` serta `database:reset` melakukannya sebelum menghapus apa pun. Berikan URL direct, di sini dari variabel milikmu sendiri:

```sh
kiseri --database-url "$DATABASE_URL_UNPOOLED" migration:run
```

## Compute yang tertidur {#suspended-compute}

Neon menidurkan compute yang tidak dipakai siapa pun, dan koneksi berikutnya membangunkannya. Koneksi pertama itu lebih lama: dalam satu pengukuran, `kiseri sql` butuh 4,3 detik di compute yang tertidur dan 0,6 detik di compute yang sedang berjalan. Secara default driver menyerah setelah 5 detik untuk satu percobaan koneksi, jadi beri waktu lebih kalau compute-mu bisa tertidur:

```rust
use std::time::Duration;

use kiseri::Kiseri;
use kiseri_postgres::{PostgresDialect, PostgresDriver, TokioRuntime};

let driver = PostgresDriver::builder(
    "postgres://hermione:crookshanks@ep-owl-pooler.eu-central-1.aws.neon.tech/hogwarts?sslmode=require&channel_binding=require",
)
.runtime(TokioRuntime::new())
.connect_timeout(Duration::from_secs(15))
.build()?;
let db = Kiseri::new(PostgresDialect::new(driver));
```

Perintah `kiseri` tetap memakai batas 5 detik. Jalankan lagi perintahnya kalau percobaan pertama melewati batas waktu.

## Batasan {#limits}

- **Kiseri menjangkau Neon lewat TCP saja.** Antarmuka HTTP atau WebSocket milik Neon tidak dipakai, jadi Kiseri tidak berjalan di edge runtime yang tidak punya socket TCP.
- **Tes terhadap Neon dijalankan manual.** Tes itu mencakup kedua endpoint: query, transaksi, stream, pembatalan, migration, dan pemeriksaan sertifikat. Di CI, suite Postgres berjalan lewat PgBouncer dalam transaction mode.
