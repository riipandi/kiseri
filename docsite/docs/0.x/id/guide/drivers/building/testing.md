---
title: Menguji driver
description: "Jalankan conformance suite dari kiseri-conformance terhadap driver baru: Harness yang kamu tulis, Profile yang mencatat perbedaan yang disengaja, dan seed-nya."
---

# Menguji driver

Jangan menulis test sendiri untuk apa yang harus dilakukan setiap driver. `kiseri-conformance` adalah behavior suite yang dijalankan `kiseri-sqlite` dan `kiseri-postgres`: query, nilai, jenis error, transaksi, stream, pembatalan, schema builder, introspeksi, dan migrator. Dari crate Kiseri, suite ini hanya bergantung pada `kiseri`, jadi tidak menyebut dialect mana pun, dan crate driver milikmu menjalankannya dengan cara yang sama.

Crate ini tidak dipublikasikan (`publish = false`), jadi crate driver bergantung padanya lewat path, dari clone repositori, sebagai development dependency:

```toml
[dev-dependencies]
kiseri-conformance = { path = "../kiseri/crates/kiseri-conformance" }
```

## Yang kamu tulis

Kamu mengimplementasikan trait `Harness` pada sebuah tipe di `tests/conformance.rs`, lalu memanggil macro `conformance_tests!` dengannya. Macro mengubah setiap case menjadi satu `#[test]` di modul `conformance`.

| Item `Harness` | Fungsinya |
| --- | --- |
| `profile()` | Mengembalikan `Profile` drivermu: perbedaan yang disengaja |
| `block_on(future)` | Menjalankan future sampai selesai di runtime drivermu. Driver yang tidak butuh runtime bisa melakukan polling dengan `block_on` kecil buatannya sendiri |
| `seeded()` | Mengembalikan `Fixture` di atas database baru yang sudah berisi seed. Berjalan sekali per case, jadi databasenya harus baru setiap kali |

Seed adalah tabel `house`, `wizard`, dan `spell`, sebagai SQL untuk setiap dialect: `seed::SQLITE` dan `seed::POSTGRES`. Suite tidak punya seed untuk database lain, jadi kamu menjalankan padanan seed SQLite atau Postgres sebagai statement persiapan untuk databasemu, dan menambahkan seed milikmu ke crate kalau ingin dibagi. Driver memegang satu koneksi atau pool berisi dua, dan sebuah case tidak mengandalkan lebih dari itu.

Ini harness SQLite, yang menunjukkan setiap bagiannya:

```rust
use std::future::Future;
use std::time::Duration;

use kiseri::Kiseri;
use kiseri_conformance::{Fixture, Harness, Profile, seed};
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

struct Sqlite;

impl Harness for Sqlite {
    fn profile() -> Profile {
        Profile {
            reports_insert_id: true,
            native_value_types: false,
            unique_violation_code: Some("2067"),
            primary_key_violation_code: Some("1555"),
            missing_table_code: Some("1"),
            single_connection: true,
            transaction_settings: false,
            aborts_after_error: false,
            temp_tables: true,
            ignore_query_finishes: true,
            migration_lock: true,
            endless_number: "(with recursive c(x) as (select 1 union all select x + 1 from c) select count(*) from c)",
            slow_number: "(with recursive c(x) as (select 1 union all select x + 1 from c where x < 4000000) select count(*) from c)",
        }
    }

    fn block_on<T>(future: impl Future<Output = T>) -> T {
        common::block_on(future)
    }

    async fn seeded() -> Fixture {
        // A short wait, so a case that finds the connection held fails soon.
        let driver = SqliteDriver::in_memory()
            .unwrap()
            .acquire_timeout(Duration::from_millis(300));
        common::run(&driver, seed::SQLITE).await.unwrap();
        let db = Kiseri::new(SqliteDialect::new(driver.clone()));
        Fixture::new(db, driver, Self::profile(), ())
    }
}

kiseri_conformance::conformance_tests!(Sqlite);
```

`common` adalah modul helper milik crate test itu sendiri: `block_on`-nya dan `run` yang mengirim satu statement persiapan lewat driver.

## `Profile`

Di tempat driver berbeda dengan sengaja, perbedaannya adalah field `Profile` yang di-assert sebuah case. Driver menyatakan bagaimana ia berbeda; ia tidak pernah melewati sebuah case.

| Field | Atur ke `true` atau sebuah nilai ketika |
| --- | --- |
| `reports_insert_id` | Insert melaporkan id row baru di `InsertResult::insert_id` (SQLite melakukannya, Postgres tidak) |
| `native_value_types` | JSON, UUID, dan tanggal kembali sebagai varian `Value`-nya sendiri, bukan teks atau byte (Postgres) |
| `unique_violation_code`, `primary_key_violation_code`, `missing_table_code` | Tipenya `Option<&str>`: `DatabaseError::code` yang diberikan databasemu untuk kegagalan tersebut sebagai `Some`, atau `None` bila databasemu tidak mengirim kode. Case lalu meng-assert bahwa `code()` adalah `None` dan tetap memeriksa `kind()` |
| `single_connection` | `Kiseri` luar tidak menemukan koneksi selama transaksi memegang satu-satunya koneksi, dan gagal dengan `ConnectionBusy` setelah timeout driver |
| `transaction_settings` | `set_isolation_level` dan `set_access_mode` sampai ke database, sehingga transaksi read-only menolak write |
| `aborts_after_error` | Statement yang gagal membuat transaksi tidak bisa dipakai sampai rollback, dan commit mengembalikan `TransactionAborted` |
| `temp_tables` | Driver bisa membuat tabel `temp`, yang hidup dan mati bersama koneksi yang membuatnya. Tanpa ini, case yang mengunci satu koneksi memakai tabel biasa, yang terlihat oleh semua koneksi |
| `ignore_query_finishes` | Di bawah `CancelStrategy::IgnoreQuery`, statement yang di-drop tetap berjalan sampai selesai dan commit. Tanpa ini, database membatalkan statement saat pemanggilnya pergi, dan case meng-assert bahwa perubahannya tidak pernah masuk |
| `migration_lock` | Dua migrator pada satu database berjalan bergantian, sehingga setiap migrasi berjalan sekali dan keduanya selesai (SQLite lewat koneksi tunggalnya, Postgres lewat advisory lock). Tanpa ini, case hanya meng-assert bahwa setidaknya satu migrator selesai dan tidak ada migrasi yang tercatat dua kali |
| `endless_number`, `slow_number` | Teks dialect: scalar subquery yang tidak pernah kembali, dan yang kembali setelah sejenak. Case pembatalan memakainya |

Perbedaan yang tidak punya field di sini adalah pertanyaan untuk suite, bukan alasan untuk melewati sebuah case.

## Menjalankannya

Suite berjalan dengan `cargo test` biasa. Case nilai (`json_round_trips`, `uuid_round_trips`, `dates_and_timestamps_round_trip`) hanya dihasilkan ketika crate drivermu punya feature Cargo dengan nama itu, itulah sebabnya crate driver meneruskan `json`, `uuid`, dan `jiff` ke `kiseri`.

Untuk melihat case mana yang gagal pada sebuah driver, baca nama test-nya: masing-masing menyatakan apa yang diperiksanya, seperti `a_dropped_long_query_is_interrupted` atau `a_unique_violation_maps_to_its_kind`. Case-case ini mencakup kontrak [driver](/guide/drivers/building/driver): transaksi yang di-rollback saat di-drop, stream yang berakhir pada error, jenis error, dan pembatalan.
