---
title: Migration Rust
description: Tulis migration sebagai file Rust dengan fungsi async up dan down, dan tanam folder berisi migration SQL dan Rust ke binary dengan migrations!.
---

# Migration Rust {#rust-migrations}

Migration Rust adalah file bernama `<version>_<name>.rs` (lihat [nama dan urutan](/guide/migrations#name-and-order)). Pakai ini ketika sebuah perubahan butuh kode, misalnya [schema builder](/guide/schema) dan query builder dalam satu file. Halaman ini membahas bentuk file dan macro `migrations!`, yang mengompilasi folder migration SQL dan Rust ke dalam binary-mu.

## File-nya

File mendefinisikan `up`, dan opsional `down`, sebagai fungsi async dengan signature berikut. Ia menerima `QueryCreator`, handle yang punya query builder dan `schema()`, sehingga sebuah migration bisa membuat tabel dan mengisinya dalam file yang sama.

```rust
use kiseri::{QueryCreator, Result};

pub async fn up(db: &QueryCreator) -> Result<()> {
    db.insert_into("house")
        .values([("id", 1.into()), ("name", "Gryffindor".into())])
        .execute()
        .await?;
    db.insert_into("house")
        .values([("id", 2.into()), ("name", "Ravenclaw".into())])
        .execute()
        .await?;
    Ok(())
}

pub async fn down(db: &QueryCreator) -> Result<()> {
    db.delete_from("house").execute().await?;
    Ok(())
}
```

Tambahkan `pub const TRANSACTION: bool = false;` untuk menjalankan migration di luar transaksi. Migration Rust tanpa `down` tidak bisa di-rollback.

[Statement yang tidak bisa berjalan dalam transaksi](/guide/migrations/sql#statements-that-cannot-run-in-a-transaction) menjelaskan kapan harus keluar dari transaksi. Bentuk SQL dari `TRANSACTION` adalah marker `-- +kiseri-no-transaction`.

## DDL raw {#raw-ddl}

Schema builder mencakup tabel dan index, bukan view. Migration menjalankan apa yang tidak mereka tulis sebagai statement raw: [`sql::raw(..).execute(db)`](/guide/query-builder/raw-sql#run-a-statement) mengirimnya apa adanya, di koneksi migration dan di dalam transaksinya.

```rust
use kiseri::{QueryCreator, Result, sql};

pub async fn up(db: &QueryCreator) -> Result<()> {
    sql::raw(
        "create view gryffindor as \
         select wizard.first_name, wizard.last_name \
         from wizard inner join house on house.id = wizard.house_id \
         where house.name = 'Gryffindor'",
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn down(db: &QueryCreator) -> Result<()> {
    sql::raw("drop view gryffindor").execute(db).await?;
    Ok(())
}
```

[`sqlite-embedded-rust-migrations`](https://github.com/riipandi/kiseri/tree/main/examples/sqlite-embedded-rust-migrations) menjalankan migration ini. Statement yang tidak bisa dijalankan database di dalam transaksi butuh `pub const TRANSACTION: bool = false;` seperti di atas.

## Menanam folder dengan `migrations!` {#embed-a-folder-with-migrations}

`kiseri::migrations!("migrations")` membaca folder saat crate-mu dikompilasi dan mengembalikan migration sebagai `Vec<Migration>`. Ia butuh feature `macros` pada `kiseri`. Kedua jenis ditanam, jadi binary membawa migration-nya sendiri dan tidak butuh file saat dijalankan.

```toml
[dependencies]
kiseri = { version = "0.9", features = ["macros"] }
```

Path-nya relatif terhadap manifest crate yang memanggil macro. Path yang keluar dari crate, folder atau file symlink, nama file yang tidak bisa di-parse, dua file dengan satu version, dan file Rust tanpa `up` adalah error kompilasi yang menyebut file-nya.

Tambahkan `build.rs` ini di sebelah `Cargo.toml`. Ini wajib, bukan opsional:

```rust
fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
```

Cargo membangun ulang crate ketika file yang ditanam macro berubah, jadi perubahan pada migration yang sudah ada selalu terdeteksi. File yang ditambahkan ke folder adalah soal lain: melacak folder dari dalam macro masih belum stabil di Rust, jadi tanpa baris `build.rs` migration baru tidak muncul sampai crate dibangun ulang karena alasan lain. Migration itu hilang tanpa suara, dan itulah sebabnya baris tersebut wajib.

Dua contoh yang bisa dijalankan menunjukkannya dari awal sampai akhir: [`sqlite-embedded-sql-migrations`](https://github.com/riipandi/kiseri/tree/main/examples/sqlite-embedded-sql-migrations) untuk file SQL dan [`sqlite-embedded-rust-migrations`](https://github.com/riipandi/kiseri/tree/main/examples/sqlite-embedded-rust-migrations) untuk file Rust dengan sebuah file SQL di sampingnya.

## Selanjutnya

- [Menjalankan migration](/guide/migrations/running) menyerahkan daftar yang ditanam ke `Migrator`, atau ke perintah `kiseri` lewat binary runner.
- [Migration SQL](/guide/migrations/sql) membahas jenis lainnya, yang juga ditanam oleh `migrations!`.
