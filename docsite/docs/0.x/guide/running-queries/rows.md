---
title: Reading a row
description: Read a column of a row by name or position, and which Rust types each kind of column converts to.
---

# Reading a row

:::warning Unreleased
Running queries works in the repository on SQLite and Postgres. Nothing is released yet, and names and signatures can change before v0.1.0. See [Installation](/guide/installation#try-the-library).
:::

The snippets use the `house` and `wizard` tables and the `db` from [the overview](/guide/running-queries); `run_statement` is the helper from [A schema to run against](/guide/running-queries#a-schema-to-run-against). They run inside an `async fn` that returns `kiseri::Result<()>`.

A `Row` holds the column names and the values of one result row. `Row::get::<T>` reads a column by name or by position:

```rust
db.insert_into("wizard")
    .values(vec![
        vec![("first_name", "Harry".into()), ("last_name", "Potter".into()), ("house_id", 1.into()), ("wand", "Holly".into())],
        vec![("first_name", "Hermione".into()), ("last_name", "Granger".into()), ("house_id", 1.into())],
        vec![("first_name", "Draco".into()), ("last_name", "Malfoy".into()), ("house_id", 2.into())],
    ])
    .execute_result()
    .await?;

let rows = db
    .select_from("wizard")
    .select(["first_name", "wand"])
    .and_where("house_id", "=", 1)
    .order_by("first_name")
    .execute()
    .await?;
for row in &rows {
    let first_name: String = row.get("first_name")?;
    let wand: Option<String> = row.get("wand")?;
    println!("{first_name}: {wand:?}");
}
println!("{}", rows[0].get::<String>(0)?);
```

```text
Harry: Some("Holly")
Hermione: None
Harry
```

To read only the first row, use `execute_take_first`, which gives `None` for an empty result, or `execute_take_first_or_throw`, which gives an error:

```rust
let draco = db
    .select_from("wizard")
    .select(["first_name"])
    .and_where("last_name", "=", "Malfoy")
    .execute_take_first()
    .await?;
println!("{:?}", draco.map(|row| row.get::<String>("first_name")));

let nobody = db
    .select_from("wizard")
    .select(["first_name"])
    .and_where("last_name", "=", "Riddle")
    .execute_take_first()
    .await?;
println!("{nobody:?}");

let error = db
    .select_from("wizard")
    .select(["first_name"])
    .and_where("last_name", "=", "Riddle")
    .execute_take_first_or_throw()
    .await
    .unwrap_err();
println!("{error}");
```

```text
Some(Ok("Draco"))
None
the query returned no row
```

## What a column converts to

`get` converts the column's `Value` to the type you name. These types work without a feature: `bool`, `i8` to `i64`, `isize`, `u8` to `u64`, `usize`, `f64`, `String`, `Vec<u8>`, `Option<T>`, and `Value` itself. With the `json`, `uuid`, and `jiff` features on, `serde_json::Value`, `uuid::Uuid`, and the `jiff` date, time, and timestamp types work too.

- Integers check their range: reading `3000000000` as an `i32` fails instead of wrapping.
- `null` reads only as `Option<T>` (as `None`) or as `Value`. Any other type fails.
- `bool` also reads the integers `0` and `1`, because SQLite stores booleans as integers.
- Floats and integers do not convert to each other.
- JSON, dates, times, timestamps, and UUIDs also read from the text or bytes that SQLite stores them as ([see the SQLite driver](/guide/drivers/official/sqlite#how-sqlite-stores-values)).

A column that is not in the row is `Error::ColumnNotFound`. A value that does not fit the type is `Error::Decode`, and its message names the column and the two types, never the value:

```rust
let row = db
    .select_from("wizard")
    .select(["first_name", "house_id"])
    .and_where("last_name", "=", "Potter")
    .execute_take_first_or_throw()
    .await?;
println!("{}", row.get::<String>("middle_name").unwrap_err());
println!("{}", row.get::<String>("house_id").unwrap_err());
println!("{}", row.get::<u8>("house_id")?);
println!("{:?}", row.columns());
println!("{:?}", row.values());
```

```text
no column `middle_name` in the row
cannot decode column `house_id`: expected text, found integer
1
["first_name", "house_id"]
[Text("Harry"), I64(1)]
```

When two columns share a name, the first one wins.
