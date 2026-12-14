---
title: Running queries
description: Run a query on SQLite or Postgres, read rows by name or into your own struct with FromRow, and stream large results.
---

# Running queries

:::warning Unreleased
Running queries works in the repository on SQLite and Postgres. Nothing is released yet: the crates on crates.io (0.0.0) have no API, so you need a [local checkout](/guide/installation#try-the-library). Names and signatures can change before v0.1.0.
:::

A builder that you `compile()` gives SQL text. The same builder, on an instance that holds a driver, runs the query. This page covers the execute methods, reading rows, `#[derive(FromRow)]`, and streams. [Transactions](/guide/transactions), [drivers](/guide/drivers), [errors](/guide/errors), and [cancellation](/guide/cancellation) have their own pages.

The snippets on this page run inside an `async fn` that returns `kiseri::Result<()>`. The SQLite driver needs no async runtime; the Postgres driver runs on the runtime you give it ([Postgres driver](/guide/drivers/official/postgres)).

## Connect

A dialect takes a driver, and `Kiseri::new` takes the dialect. `Kiseri` is cheap to clone and can be shared across threads.

```rust
use kiseri::Kiseri;
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

let driver = SqliteDriver::in_memory()?;
let db = Kiseri::new(SqliteDialect::new(driver.clone()));
```

For Postgres, build the instance from `PostgresDriver::connect(url)` and `PostgresDialect::new` the same way: see [Postgres driver](/guide/drivers/official/postgres).

## A schema to run against

The examples use these two tables. Create them with the [schema builders](/guide/schema), a [migration](/guide/migrations), or your database's own tool (`sqlite3`, `psql`):

```sql
create table house (id integer primary key, name text not null unique);
create table wizard (
  id integer primary key,
  first_name text not null,
  last_name text not null,
  house_id integer references house (id),
  wand text
);
```

To run a statement like these from Rust, for example to set up a test database, hand it to the driver:

```rust
use kiseri::driver::Driver;
use kiseri::operation_node::{RawNode, RootNode};
use kiseri::{CompiledQuery, QueryId};

async fn run_statement(driver: &impl Driver, sql: &'static str) -> kiseri::Result<()> {
    let query = CompiledQuery {
        sql: sql.to_owned(),
        parameters: Vec::new(),
        query: RootNode::Raw(RawNode::new(sql, Vec::new())),
        query_id: QueryId::new(),
    };
    let mut connection = driver.acquire_connection().await?;
    connection.execute_query(&query).await?;
    driver.release_connection(connection).await
}

run_statement(&driver, "create table house (id integer primary key, name text not null unique)").await?;
run_statement(
    &driver,
    "create table wizard (id integer primary key, first_name text not null, last_name text not null, house_id integer references house (id), wand text)",
)
.await?;
```

## The execute methods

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
| `stream`, `stream_as::<T>` | Rows one at a time: [below](#streams) |

`T` is any type that implements `FromRow`: `Row` itself, or a struct that derives it ([below](#decode-rows-into-a-struct)).

### Write results

`execute_result` returns an `InsertResult`, `UpdateResult`, or `DeleteResult`:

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

## Reading a row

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

### What a column converts to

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

## Decode rows into a struct

Turn on the `macros` feature of `kiseri` and derive `FromRow`. Each field is read from the column of the same name with `Row::get`:

```rust
use kiseri::FromRow;

#[derive(Debug, FromRow)]
struct Wizard {
    first_name: String,
    last_name: String,
    wand: Option<String>,
}

let wizards = db
    .select_from("wizard")
    .select(["first_name", "last_name", "wand"])
    .order_by("first_name")
    .execute_as::<Wizard>()
    .await?;
println!("{wizards:?}");

let riddle = db
    .select_from("wizard")
    .select(["first_name", "last_name", "wand"])
    .and_where("last_name", "=", "Riddle")
    .execute_take_first_or_throw_as::<Wizard>()
    .await;
println!("{riddle:?}");
```

```text
[Wizard { first_name: "Draco", last_name: "Malfoy", wand: None }, Wizard { first_name: "Harry", last_name: "Potter", wand: Some("Holly") }, Wizard { first_name: "Hermione", last_name: "Granger", wand: None }]
Err(NoResult)
```

The derive works on structs with named fields. A tuple struct, an enum, or a union is a compile error.

### Attributes

`#[kiseri(...)]` changes how a column is read. One attribute goes on the struct:

| Attribute | Effect |
| --- | --- |
| `rename_all = "camelCase"` | Maps every field name to a column name by a rule: `snake_case`, `lowercase`, `UPPERCASE`, `camelCase`, `PascalCase`, `SCREAMING_SNAKE_CASE`, or `kebab-case` |

The rest go on a field:

| Attribute | Effect |
| --- | --- |
| `rename = "column"` | Reads this column instead of the field name. It wins over `rename_all` |
| `default` | Uses `Default::default()` when the column is missing from the row. A column that is there but does not decode still fails |
| `try_from = "i64"` | Reads the column as that type, then converts with `TryFrom`. A failed conversion is `Error::Decode` |
| `json` | Reads a JSON column and deserializes it into the field's type, which must implement `serde::Deserialize`. Needs the `json` feature. A SQL `null` reads as JSON `null`, so an `Option` field gets `None` |
| `flatten` | Reads the field from the same row with its own `FromRow`, taking no column of its own |

`flatten` can combine only with `default`. `json`, `try_from`, and `flatten` exclude each other.

```rust
use kiseri::FromRow;
use serde::Deserialize;

#[derive(Debug, FromRow)]
struct Wand {
    wood: String,
    core: String,
}

#[derive(Debug, Deserialize)]
struct Spell {
    name: String,
}

#[derive(Debug, FromRow)]
#[kiseri(rename_all = "camelCase")]
struct Student {
    first_name: String,
    #[kiseri(rename = "houseName")]
    house: String,
    #[kiseri(default)]
    owl: String,
    #[kiseri(try_from = "i64")]
    year: u8,
    #[kiseri(json)]
    spells: Vec<Spell>,
    #[kiseri(flatten)]
    wand: Wand,
}

run_statement(
    &driver,
    "create table student (firstName text, houseName text, year integer, spells text, wood text, core text)",
)
.await?;
db.insert_into("student")
    .values([
        ("firstName", "Hermione".into()),
        ("houseName", "Gryffindor".into()),
        ("year", 5.into()),
        ("spells", r#"[{"name": "Alohomora"}]"#.into()),
        ("wood", "Vine".into()),
        ("core", "Dragon heartstring".into()),
    ])
    .execute_result()
    .await?;

let students = db.select_from("student").select_all().execute_as::<Student>().await?;
println!("{students:?}");
```

```text
[Student { first_name: "Hermione", house: "Gryffindor", owl: "", year: 5, spells: [Spell { name: "Alohomora" }], wand: Wand { wood: "Vine", core: "Dragon heartstring" } }]
```

Here `first_name` reads the column `firstName`, and `owl` takes `String::default()` because the table has no such column. This snippet needs `kiseri` with `macros` and `json`, and `serde` with its `derive` feature.

## Streams

`stream(chunk_size)` runs the query and yields its rows one at a time instead of collecting them. `stream_as::<T>(chunk_size)` decodes each row as `T`. Both return a `futures_core::Stream` of `Result` items. Add `futures-util` (or any crate with a `next` for streams) to read one:

```rust
use futures_util::StreamExt;
use kiseri::FromRow;

#[derive(Debug, FromRow)]
struct WizardName {
    first_name: String,
}

let mut rows = db.select_from("wizard").select(["first_name"]).order_by("id").stream(100);
while let Some(row) = rows.next().await {
    println!("{}", row?.get::<String>("first_name")?);
}

let mut names = db.select_from("wizard").select(["first_name"]).order_by("id").stream_as::<WizardName>(2);
while let Some(name) = names.next().await {
    println!("{:?}", name?);
}
```

```text
Harry
Hermione
Draco
WizardName { first_name: "Harry" }
WizardName { first_name: "Hermione" }
WizardName { first_name: "Draco" }
```

- `chunk_size` is how many rows the driver reads per round trip.
- The stream holds one connection until it ends or you drop it, and it does not borrow the builder. Inside a [transaction](/guide/transactions#streams-hold-the-connection), the transaction's other queries wait until the stream ends or is dropped.
- An error ends the stream after it is yielded. A query that does not compile yields its error as the only item.
- Dropping a stream before its end cancels the query as the [cancel strategy](/guide/cancellation) says.

## Without a driver

A dialect made with `compile_only()` has no driver. It compiles queries, and running one returns `Error::NoDriver`:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());
let error = db.select_from("wizard").select_all().execute().await.unwrap_err();
println!("{error}");
```

```text
the dialect has no driver; it can compile queries but not run them
```

## Next

- [Transactions and connections](/guide/transactions) for several queries that succeed or fail together.
- [Errors](/guide/errors) for the `Error` variants and how to match on a database failure.
