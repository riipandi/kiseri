---
title: Method execute
description: Method execute yang dimiliki setiap builder select, insert, update, dan delete, serta ringkasan hasil sebuah write.
---

# Method execute

:::warning Belum dirilis
Menjalankan query sudah berjalan di repositori untuk SQLite dan Postgres. Belum ada yang dirilis, dan nama serta signature bisa berubah sebelum v0.1.0. Lihat [Instalasi](/guide/installation#try-the-library).
:::

Snippet memakai tabel `house` dan `wizard` serta `db` dari [ikhtisar](/guide/running-queries); `run_statement` adalah helper dari [Schema untuk dijalankan](/guide/running-queries#a-schema-to-run-against). Semuanya berjalan di dalam `async fn` yang mengembalikan `kiseri::Result<()>`.

Setiap builder select, insert, update, dan delete punya set method yang sama. Semuanya menerima `&self`, jadi sebuah builder bisa dijalankan lebih dari sekali.

| Method | Mengembalikan |
| --- | --- |
| `execute` | `Vec<Row>`: row dari sebuah `select`, atau dari write dengan `returning`. Write tanpa `returning` tidak menghasilkan row |
| `execute_take_first` | `Option<Row>`: row pertama, atau `None` |
| `execute_take_first_or_throw` | Row pertama, atau `Error::NoResult` kalau tidak ada. Ia mengembalikan error; tidak ada yang panic |
| `execute_as::<T>` | `Vec<T>`, setiap row di-decode sebagai `T` |
| `execute_take_first_as::<T>` | `Option<T>` |
| `execute_take_first_or_throw_as::<T>` | `T`, atau `Error::NoResult` |
| `execute_result` | Ringkasan sebuah `insert`, `update`, atau `delete`, satu-satunya cara untuk membaca berapa row yang diubahnya |
| `stream`, `stream_as::<T>` | Row satu per satu: [Stream](/guide/running-queries/streams) |

`T` adalah tipe apa pun yang mengimplementasikan `FromRow`: `Row` sendiri, atau struct yang men-derive-nya ([Decode row ke struct](/guide/running-queries/from-row)).

## Hasil write {#write-results}

`execute_result` mengembalikan `InsertResult`, `UpdateResult`, `DeleteResult`, atau (untuk [merge](/guide/query-builder/writes#merge-into)) `MergeResult`:

```rust
let houses = db
    .insert_into("house")
    .values(vec![
        vec![("name", "Gryffindor".into())],
        vec![("name", "Slytherin".into())],
    ])
    .execute_result()
    .await?;
println!("{houses:?}");

let harry = db
    .insert_into("wizard")
    .values([("first_name", "Harry".into()), ("last_name", "Potter".into()), ("house_id", 1.into())])
    .execute_result()
    .await?;
println!("{harry:?}");

let updated = db
    .update_table("wizard")
    .set("wand", "Holly, 11 inches")
    .and_where("last_name", "=", "Potter")
    .execute_result()
    .await?;
println!("{updated:?}");

let deleted = db.delete_from("wizard").and_where("last_name", "=", "Potter").execute_result().await?;
println!("{deleted:?}");
```

```text
InsertResult { insert_id: Some(2), num_inserted_or_updated_rows: Some(2) }
InsertResult { insert_id: Some(1), num_inserted_or_updated_rows: Some(1) }
UpdateResult { num_updated_rows: 1 }
DeleteResult { num_deleted_rows: 1 }
```

`insert_id` adalah row id dari row terakhir yang disisipkan, dan hanya SQLite yang melaporkannya. Di Postgres nilainya `None`: tambahkan `.returning("id")` dan baca row-nya.
