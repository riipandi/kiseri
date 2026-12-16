---
title: The execute methods
description: The execute methods every select, insert, update, and delete builder has, and the summary of a write.
---

# The execute methods

:::warning Unreleased
Running queries works in the repository on SQLite and Postgres. Nothing is released yet, and names and signatures can change before v0.1.0. See [Installation](/guide/installation#try-the-library).
:::

The snippets use the `house` and `wizard` tables and the `db` from [the overview](/guide/running-queries); `run_statement` is the helper from [A schema to run against](/guide/running-queries#a-schema-to-run-against). They run inside an `async fn` that returns `kiseri::Result<()>`.

Every select, insert, update, and delete builder has the same set. They take `&self`, so a builder can run more than once.

| Method | Returns |
| --- | --- |
| `execute` | `Vec<Row>`: the rows of a `select`, or of a write with `returning`. A write without `returning` gives no rows |
| `execute_take_first` | `Option<Row>`: the first row, or `None` |
| `execute_take_first_or_throw` | The first row, or `Error::NoResult` when there is none. It returns the error; nothing panics |
| `execute_as::<T>` | `Vec<T>`, each row decoded as `T` |
| `execute_take_first_as::<T>` | `Option<T>` |
| `execute_take_first_or_throw_as::<T>` | `T`, or `Error::NoResult` |
| `execute_result` | The summary of an `insert`, `update`, or `delete`, which is the only way to read how many rows it changed |
| `stream`, `stream_as::<T>` | Rows one at a time: [Streams](/guide/running-queries/streams) |

`T` is any type that implements `FromRow`: `Row` itself, or a struct that derives it ([Decode rows into a struct](/guide/running-queries/from-row)).

## Write results

`execute_result` returns an `InsertResult`, `UpdateResult`, `DeleteResult`, or (for a [merge](/guide/query-builder/writes#merge-into)) `MergeResult`:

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

`insert_id` is the row id of the last inserted row, and only SQLite reports it. On Postgres it is `None`: add `.returning("id")` and read the row instead.
