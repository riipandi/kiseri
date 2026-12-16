---
title: Seed
description: "Tulis dan jalankan file seed dengan seed:create dan seed:run, serta cara sebuah seed dibaca dan diterapkan."
---

# Seed

:::warning Belum dirilis
Perintah seed sudah jalan di repositori, di SQLite dan Postgres. Belum ada yang dirilis, dan nama serta flag bisa berubah sebelum v0.1.0. [Perintah `kiseri`](/guide/cli) menjelaskan cara membangun binary dari checkout.
:::

## seed:create {#seedcreate}

`kiseri seed:create <name> [--rust]` menulis `<name>.sql` di folder seed, membuat foldernya kalau perlu. Namanya snake case, seperti pada migration. Seed tidak punya awalan versi, karena seed berjalan berdasarkan urutan nama. File dimulai dengan dua baris komentar dan tidak pernah ditimpa. `--rust` menulis file `.rs` sebagai ganti file `.sql`; lihat [Seed Rust](#rust-seeds).

## seed:run {#seedrun}

`kiseri seed:run [--only <name>]` menjalankan setiap seed di folder seed, diurutkan berdasarkan nama file: file `.sql`, dan file `.rs` lewat [binary-mu sendiri](#rust-seeds).

Seed tidak punya marker: seluruh file adalah skripnya. Statement dipecah seperti pada bagian up sebuah migration, jadi `-- +kiseri-statement-begin` dan `-- +kiseri-statement-end` menjaga isi function tetap dalam satu statement. Marker `-- +kiseri-up`, `-- +kiseri-down`, dan `-- +kiseri-no-transaction` adalah error di dalam seed.

Setiap seed berjalan di transaksinya sendiri. Statement pertama yang gagal (atau, untuk seed Rust, error pertama) me-rollback seed itu dan menghentikan run; seed sebelumnya tetap diterapkan.

```text
seeded  sort_houses  (0 ms)
```

Kalau gagal, stderr mendapat `failed  <name>  (rolled back)` lalu baris `error:`. Tanpa file seed, perintah mencetak `no seeds to run`.

Setiap seed dibaca dan dipecah sebelum yang pertama berjalan, jadi file yang tidak bisa di-parse menghentikan perintah tanpa mengubah apa pun. `--only` menerima nama file dengan atau tanpa `.sql`, dan gagal kalau tidak ada seed dengan nama itu. `--only` menerima nama file dengan atau tanpa ekstensinya. Tidak ada yang mencatat bahwa seed sudah berjalan, jadi tulis setiap seed supaya aman dijalankan lagi.

## Seed Rust {#rust-seeds}

Seed yang butuh lebih dari sekadar statement (row yang dibuat dalam loop, lookup sebelum insert) bisa berupa file Rust di folder seed, di samping yang SQL. Ia mendefinisikan satu function, `seed`, dan berjalan di transaksinya sendiri seperti seed SQL. `kiseri seed:create b_first_years --rust` menulis file dengan `seed` yang kosong, dan kamu mengisinya:

```rust
// seeds/b_first_years.rs
use kiseri::{QueryCreator, Result};

pub async fn seed(db: &QueryCreator) -> Result<()> {
    for (name, house_id) in [("Harry", 1), ("Hermione", 1), ("Luna", 2)] {
        db.insert_into("wizard")
            .values([("first_name", name.into()), ("house_id", house_id.into())])
            .execute()
            .await?;
    }
    Ok(())
}
```

Binary `kiseri` tidak bisa memuat kode Rust, jadi, seperti pada [migration Rust](/guide/cli/migrations#rust-migrations), proyekmu membangun binary sendiri dan `kiseri` menyerahkan perintah kepadanya. Ketika folder seed berisi file `.rs`, `seed:run` dan flag `--seed` dari `migration:run` dan `migration:fresh` memulai `[migrations] runner` dan keluar dengan exit code-nya. Folder seed yang hanya berisi file `.sql` tetap ditangani binary `kiseri`, apa pun isi folder migration. Tanpa `runner`, perintah gagal sebelum terhubung dan menyebut key-nya:

```text
error: /home/harry/hogwarts/seeds holds Rust seeds, which the `kiseri` binary cannot run; set `runner` under `[migrations]` in kiseri.toml to the command that runs your binary, such as `runner = "cargo run --bin migrate --"`
```

Binary menyematkan folder dengan `seeds!` dan menyerahkan daftarnya ke `kiseri_cli::run`, di samping migration (berikan `Vec::new()` kalau kamu tidak punya seed). `seeds!` butuh feature `macros` dari `kiseri`, dan, seperti `migrations!`, sebuah `build.rs` yang memberi tahu Cargo untuk mengawasi folder, karena macro tidak bisa melihat file yang kamu tambahkan:

```rust
// src/bin/migrate.rs
use std::process::ExitCode;

fn main() -> ExitCode {
    kiseri_cli::run(kiseri::migrations!("migrations"), kiseri::seeds!("seeds"))
}
```

```rust
// build.rs
fn main() {
    println!("cargo:rerun-if-changed=migrations");
    println!("cargo:rerun-if-changed=seeds");
}
```

```toml
[migrations]
runner = "cargo run --quiet --bin migrate --"
```

Dengan folder `seeds` yang berisi `a_houses.sql` dan `b_first_years.rs`, `kiseri` menjangkau keduanya, berdasarkan urutan nama file:

```text
$ kiseri migration:run --seed
migrated  00000001_create_house_table  (0 ms)
migrated  00000002_create_wizard_table  (0 ms)
seeded  a_houses  (0 ms)
seeded  b_first_years  (0 ms)
```

Seed Rust yang gagal mencetak `failed  <name>  (rolled back)` dan error-nya, dan seed sesudahnya tidak berjalan. `seeds!` melaporkan file Rust tanpa `pub async fn seed(db: &kiseri::QueryCreator) -> kiseri::Result<()>`, file yang tidak bisa dibaca, dan file `.sql` serta `.rs` dengan nama sama sebagai compile error yang menyebut filenya.

Aplikasi bisa menjalankan seed-nya tanpa CLI: `seeds!` mengembalikan `Vec<kiseri::migration::Seed>`, dan `seed.run(&db).await` menjalankan satu seed di transaksinya. `Seed::validate` memeriksa bahwa seed SQL bisa di-parse sebelum apa pun berjalan.
