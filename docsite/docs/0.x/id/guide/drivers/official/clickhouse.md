---
title: Driver ClickHouse
description: Terhubung ke ClickHouse lewat HTTP, pilih engine, masukkan banyak baris, dan lihat cara kerja update, null, setting, error, dan lock migrasi, serta apa yang tidak bisa dijalankan ClickHouse.
---

# Driver ClickHouse

`kiseri-clickhouse` menjalankan Kiseri di ClickHouse, server database untuk analitik. Crate ini punya dialect ClickHouse (query compiler, adapter, dan introspector) dan driver di atas client resmi `clickhouse`, lewat HTTP. Driver berjalan di tokio.

ClickHouse menyimpan kolom, bukan baris, dan melepas beberapa hal yang dimiliki database lain: transaksi, key yang unik, dan update cepat untuk satu baris. Halaman ini membahas apa yang ditulis Kiseri untuknya, apa yang ditolak, dan di mana query yang sama punya arti lain.

## Instalasi {#install}

```toml
[dependencies]
kiseri = "0.9"
kiseri-clickhouse = "0.9"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

Crate ini punya feature berikut:

- `driver` aktif secara default. Ia membangun `ClickhouseDriver` dan client-nya. Dengan `default-features = false`, crate-nya hanya dialect: `ClickhouseDialect::compile_only()` mengompilasi SQL ClickHouse.
- `json`, `uuid`, dan `jiff` menyalakan feature `kiseri` yang bernama sama dan membuat driver mengirim dan membaca nilai-nilai itu: lihat [Nilai](#values).

## Versi yang didukung {#supported-versions}

CI menjalankan ClickHouse 26.3 dan 26.8, dua rilis long-term support. Server yang lebih lama belum diuji, begitu juga ClickHouse Cloud, cluster, dan replicated table.

## Terhubung {#connect}

```rust
use kiseri::Kiseri;
use kiseri_clickhouse::{ClickhouseDialect, ClickhouseDriver};

let driver = ClickhouseDriver::connect("clickhouse://harry:hedwig@localhost:8123/hogwarts")?;
let db = Kiseri::new(ClickhouseDialect::new(driver));
```

| URL | Terhubung lewat | Port default |
| --- | --- | --- |
| `clickhouse://user:password@host:port/database` | HTTP biasa | 8123 |
| `clickhouses://user:password@host:port/database` | TLS, sertifikatnya diperiksa terhadap root Mozilla yang dibawa crate | 8443 |

Port-nya adalah port HTTP, bukan 9000, yang memakai protokol native ClickHouse. Tulis karakter khusus di nama user, password, atau database dalam bentuk percent-encoded. URL tidak menerima parameter: setting ditulis lewat [builder](#settings).

Lewat HTTP biasa, password, query, dan hasilnya melintasi jaringan tanpa enkripsi, jadi pakai `clickhouse://` di jaringan yang kamu percaya. Driver tidak punya opsi untuk sertifikat dari otoritas privat.

Buat driver di dalam runtime tokio. `connect` tidak mengirim apa pun, jadi host atau password yang salah baru gagal di query pertama.

Setiap statement adalah satu request HTTP sendiri. Tidak ada pool yang perlu diatur dan tidak ada session: `set` atau tabel sementara dari raw SQL sudah hilang di statement berikutnya.

## Setting {#settings}

`ClickhouseDriver::builder(url)` menerima setting ClickHouse dan mengirimnya di setiap request:

```rust
let driver = ClickhouseDriver::builder("clickhouse://harry:hedwig@localhost:8123/hogwarts")
    .setting("max_execution_time", "30")
    .setting("max_result_rows", "100000")
    .build()?;
```

Driver mengirim enam setting secara default. Tanpa itu, ClickHouse menyimpan atau mengembalikan nilai yang tidak kamu minta, tanpa error, atau menjawab sebelum perubahan diterapkan:

| Setting | Dengan setting ini |
| --- | --- |
| `join_use_nulls = 1` | Baris yang tidak punya pasangan di outer join terbaca sebagai null, bukan `0` atau string kosong |
| `input_format_null_as_default = 0`, `insert_null_as_default = 0` | Null di kolom yang tidak menerimanya menjadi error, bukan nilai default type-nya |
| `cast_keep_nullable = 1` | Cast dari null tetap null |
| `mutations_sync = 1` | Update kembali setelah perubahannya diterapkan |
| `output_format_binary_write_json_as_string = 1` | Kolom `JSON` bisa dibaca |

`setting` dengan nama yang sama menggantinya, dan `default_settings(false)` tidak mengirim satu pun. User yang profilnya memakai `readonly = 1` butuh `false`, karena server menolak setiap setting dari user seperti itu (kode 164).

## Membuat tabel {#tables}

Tabel butuh engine, dan engine tidak punya builder. Tulis dengan `modify_end`, setelah kolom:

```rust
use kiseri::sql;

db.schema()
    .create_table("owl_post")
    .add_column("id", "bigint")
    .add_column("sender", "varchar")
    .add_column("sent_at", "timestamp")
    .add_column("note", sql::raw("Nullable(String)"))
    .modify_end(sql::raw("engine = MergeTree order by (sender, sent_at)"))
    .execute()
    .await?;
```

```sql
create table "owl_post" ("id" bigint, "sender" varchar, "sent_at" DateTime64(6), "note" Nullable(String)) engine = MergeTree order by (sender, sent_at)
```

Tanpa engine, server memakai default-nya, `MergeTree`.

- **Kolom tidak menerima null kecuali type-nya bilang begitu.** Di database lain kolom boleh null sampai kamu memanggil `not_null()`. Di sini kebalikannya: tulis `sql::raw("Nullable(String)")` untuk kolom yang menerima null.
- **Primary key tidak unik.** Ia mengatur urutan baris di disk. Dua baris dengan key yang sama tetap tersimpan keduanya.
- **Key gabungan ditulis di `modify_end`** juga, sebagai `primary key (house, name)`.
- **`uuid`, `json`, dan `timestamp` menjadi `UUID`, `JSON`, dan `DateTime64(6)`.** Nama type ClickHouse membedakan huruf besar dan kecil, dan `timestamp` miliknya hanya menyimpan detik utuh. Nama lain dikirim seperti yang kamu tulis: `bigint` dan `varchar` jalan, sedangkan `int4`, `timestamptz`, dan `jsonb` tidak dikenal di sana.
- **`not_null()` di `alter_table` gagal di 26.3** dengan syntax error (kode 62), dan jalan di 26.8. Hilangkan saja: kolomnya memang tidak menerima null.

## Memasukkan banyak baris {#inserts}

ClickHouse lebih suka sedikit insert besar daripada banyak insert kecil. `insert` berisi nilai biasa mengirim barisnya sebagai data di samping SQL, jadi satu statement bisa membawa berapa pun baris:

```rust
use kiseri::Value;

let rows: Vec<Vec<(&str, Value)>> = (0..50_000)
    .map(|id| vec![("id", Value::I64(id)), ("sender", "Hedwig".into())])
    .collect();
let result = db.insert_into("owl_post").values(rows).execute_result().await?;
println!("{:?}", result.num_inserted_or_updated_rows);
```

```text
Some(50000)
```

Kiseri menahan semua baris di memori, jadi pecah muatan yang sangat besar menjadi beberapa insert.

Statement lain menerima paling banyak 1.000 parameter, dan driver menolak yang lebih sebelum mengirim apa pun. `insert` yang nilainya memuat ekspresi, `default`, atau byte termasuk di sini. `async_insert` tidak menggabungkan insert-insert ini.

## Update dan delete {#mutations}

`update_table` dikompilasi menjadi `alter table .. update`, yang disebut mutation oleh ClickHouse:

```rust
db.update_table("owl_post")
    .set("note", "Return to sender")
    .and_where("sender", "=", "Errol")
    .execute()
    .await?;
```

```sql
alter table "owl_post" update "note" = {p1:String} where "sender" = {p2:String}
```

- **Update itu lambat.** Server menulis ulang bagian tabel secara utuh untuknya. Cocok untuk koreksi sesekali, salah untuk counter.
- **Update kembali setelah perubahannya diterapkan.** Isi `mutations_sync` dengan `0` supaya langsung kembali dan server bekerja di belakang layar.
- **Kolom sorting key atau primary key tidak bisa di-update.** Server menolaknya.
- **Keduanya tidak melaporkan jumlah.** `num_updated_rows` dan `num_deleted_rows` selalu 0, karena server tidak memberi tahu berapa baris yang berubah.
- **Tanpa kondisi berarti semua baris.** Compiler menulis `where true`, yang diminta ClickHouse.

## Query yang dibaca berbeda {#queries}

**Alias menutupi kolom yang bernama sama.** Di SQL standar, nama polos di `where` adalah kolom. ClickHouse mengambil alias lebih dulu, jadi query ini tidak menemukan apa pun dan tidak memberi error:

```rust
db.select_from("wizard")
    .select_expr(|eb| [eb.fn_().agg("lower", ["name"]).as_("name")])
    .and_where("name", "=", "Harry")
    .execute()
    .await?;
```

Sebut tabelnya, `and_where("wizard.name", "=", "Harry")`, atau pilih alias lain.

**Set operation membuang duplikat, seperti di database lain.** ClickHouse ingin `distinct` ditulis, jadi `union`, `intersect`, dan `except` menulisnya. Kalau ada `order_by`, `limit`, atau `offset`, compiler membungkus seluruh operasinya, karena ClickHouse hanya menerapkan `limit` di akhir ke query terakhir. `order_by` lalu hanya bisa menyebut kolom yang di-select:

```sql
select * from (select "name" from "wizard" union all select "name" from "house") order by "name" limit {p1:Int64}
```

**Yang tidak punya builder ditulis dengan raw SQL:** `final`, `prewhere`, `array join`, dan `settings`. Yang terakhir bisa lewat `modify_end` di query, misalnya `sql::raw("settings max_threads = 1")`.

## Yang tidak bisa dijalankan ClickHouse {#limits}

Compiler menolak yang tidak punya sintaks di ClickHouse, dengan `Error::UnsupportedClause` dari `compile()`:

| Yang kamu tulis | Gantinya |
| --- | --- |
| `returning` | Tentukan key di kodemu, misalnya UUID, atau baca kembali barisnya |
| `on_conflict` dan bentuk upsert lain, `merge_into` | Lihat engine `ReplacingMergeTree` |
| `unique()`, foreign key, index parsial | Periksa di kodemu: ClickHouse tidak menegakkan satu pun |
| `auto_increment()` dan kolom identity | Pakai `default_to(sql::raw("generateSnowflakeID()"))`, atau UUID |
| Row lock, lateral join, `between symmetric`, path dan operator JSON | Baca JSON dengan fungsi ClickHouse di raw SQL |
| Lebih dari satu tabel, `order by`, atau `limit` di update atau delete | Taruh kondisinya di subquery |
| Kolom `stored()`, tabel sementara, primary key bernama | Tidak ada padanannya lewat builder |

```text
ClickHouse cannot run `returning` on an insert
ClickHouse cannot run `unique`
ClickHouse cannot run an auto-incrementing column
```

Beberapa bentuk sampai ke server dan gagal di sana: `default values`, `check` atau generated column yang ditulis di kolom, `as not materialized`, dan `create index`, yang butuh type index milik ClickHouse. Tulis itu dengan raw SQL.

## Tanpa transaksi {#transactions}

Memulai transaksi gagal sebelum apa pun dikirim, baik bentuk closure maupun manual:

```text
ClickHouse cannot run a transaction
```

Kiseri tidak menjalankan closure-nya tanpa transaksi, karena kegagalan di tengah jalan akan meninggalkan tulisannya tanpa peringatan. Jalankan statement langsung di `db`, dan taruh baris yang harus masuk bersama di satu `insert`.

[Migrasi](#migrations) dan [seed](/guide/cli/seeds) tetap berjalan, masing-masing tanpa transaksi. Yang gagal menyimpan apa yang sudah dikerjakannya.

## Nilai {#values}

| Type ClickHouse | Yang kamu dapat | Catatan |
| --- | --- | --- |
| `Bool` | `Value::Bool` | |
| Integer sampai 64 bit | `Value::I64` | `UInt64` di atas `i64::MAX` menjadi error |
| `Float32`, `Float64` | `Value::F64` | |
| `Decimal`, integer 128 bit ke atas, enum, `IPv4`, `IPv6` | `Value::Text` | |
| `String`, `FixedString` | `Value::Text`, atau `Value::Bytes` kalau bukan UTF-8 | ClickHouse tidak punya type untuk byte. `Vec<u8>` membaca keduanya |
| `UUID` | `Value::Uuid` | Butuh feature `uuid` |
| `Date`, `Time`, `DateTime`, `DateTime64` | Varian `jiff` | Butuh feature `jiff`. `DateTime` adalah instant, `Value::Timestamp` |
| `JSON`, `Array`, `Map`, `Tuple` | `Value::Json` | Butuh feature `json` |
| Type lain | Error yang menyebut type-nya | Cast kolomnya di query |

Nilai tidak pernah menjadi bagian dari teks SQL. Placeholder menyebut type nilainya, seperti `{p1:Int64}`, dan nilainya dikirim di sampingnya.

## Error {#errors}

`DatabaseError::code()` adalah nomor error ClickHouse, misalnya `"60"` untuk tabel yang tidak ada:

```text
database error: error 60: Unknown table expression identifier 'nowhere' in scope SELECT * FROM nowhere. (UNKNOWN_TABLE) (version 26.8.73.10 (official build))
```

Null di kolom yang tidak menerimanya adalah `NotNullViolation`, dan check yang gagal adalah `CheckViolation` beserta constraint dan tabelnya. `UniqueViolation` dan `ForeignKeyViolation` tidak pernah muncul. `as_any()` di-downcast ke `kiseri_clickhouse::ClickhouseError`.

Server mencetak nilai baris di pesan check yang gagal, dan driver membuangnya. Pesan lain masih bisa mengutip sebuah nilai, jadi jangan tampilkan error database mentah ke penggunamu.

## Pembatalan dan streaming {#cancellation}

Saat kamu men-drop future atau stream sebuah query, `CancelQuery` dan `KillSession` sama-sama menutup request dan mengirim `kill query` untuknya. `IgnoreQuery` membiarkan statement selesai. Update yang sudah mulai tetap berjalan di belakang layar, apa pun pilihanmu. Lihat [Pembatalan](/guide/operations/cancellation).

Stream membaca balasan selagi kamu menariknya. ClickHouse bisa gagal di tengah hasil yang sudah mulai dikirim: stream lalu berakhir dengan error itu, setelah baris-baris yang datang lebih dulu.

## Migrasi dan lock-nya {#migrations}

DDL tidak bisa di-rollback, jadi migrasi yang gagal di tengah jalan meninggalkan statement sebelumnya dalam keadaan diterapkan. Batasi tiap migrasi ke satu perubahan.

ClickHouse tidak punya lock yang bisa dipegang client, jadi migrator memakai tabel `kiseri_migration_lock`: hanya satu run yang berhasil membuatnya, dan run itu menghapusnya di akhir. **Run yang dimatikan paksa meninggalkan tabel itu.** Run berikutnya menunggu satu menit, lalu gagal dengan error yang menyebut tabelnya. Pastikan tidak ada migrasi yang masih berjalan, lalu hapus:

```sql
drop table kiseri_migration_lock
```

## Command `kiseri` {#cli}

Command `kiseri` menerima URL `clickhouse://` dan `clickhouses://`. Ia memberi peringatan kalau URL `clickhouse://` mengirim password ke host yang bukan lokal. `schema:generate` menulis setiap kolom ClickHouse sebagai `kiseri::Value`. Lihat [Konfigurasi](/guide/cli/configuration#the-database-url).
