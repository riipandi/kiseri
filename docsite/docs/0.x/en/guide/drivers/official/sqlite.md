---
title: SQLite driver
description: Open a SQLite file or an in-memory database, how the single connection works, and how values are stored and read back.
---

# SQLite driver

:::warning Unreleased
The SQLite driver works in the repository. Nothing is released yet, and names can change before v0.1.0. See [Installation](/guide/installation#try-the-library).
:::

## Supported versions

`SqliteDriver` runs on `rusqlite` with its `bundled` feature, which compiles SQLite 3.55.0 into your binary. You get that version whatever SQLite your system has, and it is the only version CI tests. Kiseri sets no minimum, because the driver never meets another version.

The minimum matters only when you take the compiler from `kiseri-sqlite` with `default-features = false` and run its SQL on another SQLite. Kiseri does not test that. These are SQLite's own release facts for what the compiler writes:

| Needs | SQLite |
| --- | --- |
| `right join` and `full join` | 3.39 |
| `->` and `->>` in a JSON path | 3.38 |
| `returning`, `materialized` and `not materialized` in a CTE, `drop column` | 3.35 |
| `update ... from` | 3.33 |
| Generated columns | 3.31 |
| `filter (where ...)` on an aggregate | 3.30 |
| Window functions (`over`), `rename column` | 3.25 |
| `on conflict` upserts | 3.24 |

`SqliteDriver` opens a file or an in-memory database:

```rust
use std::time::Duration;

use kiseri::Kiseri;
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

let file = SqliteDriver::open("hogwarts.db")?;
let db = Kiseri::new(SqliteDialect::new(file));

let memory = SqliteDriver::in_memory()?.acquire_timeout(Duration::from_secs(1));
let scratch = Kiseri::new(SqliteDialect::new(memory));
```

| Constructor | What it does |
| --- | --- |
| `SqliteDriver::open(path)` | Opens the database file at `path` and creates it when it does not exist |
| `SqliteDriver::in_memory()` | Opens a private in-memory database. It lives as long as the driver and its clones |
| `.acquire_timeout(duration)` | How long a caller waits for the connection before getting `Error::ConnectionBusy`. The default is 5 seconds; `Duration::MAX` waits as long as the clock can count |

## One connection on its own thread

`rusqlite` is synchronous, so the driver keeps its one connection on a dedicated thread (named `kiseri-sqlite`) and sends it commands. A query's future waits for the reply without blocking your async executor, and the crate needs no async runtime: any executor works, and so does a hand-written `block_on`.

There is one connection, so a second caller waits for it. When the acquire timeout passes first, the caller gets `Error::ConnectionBusy`. The connection is free again as soon as the value that holds it is dropped, including a query future that was cancelled in the middle. This is why the outer `Kiseri` used [inside a transaction](/guide/transactions/dropped#the-outer-instance-inside-a-transaction) returns `ConnectionBusy` instead of hanging.

A write returns its `insert_id` (`last_insert_rowid`) and its row count (`changes`) in the [result summary](/guide/running-queries/execute#write-results). SQLite ignores the isolation level and the access mode of a transaction.

## How SQLite stores values

SQLite has five storage classes, so some `Value` variants are stored in a form that you read back as another variant. Reading with `Row::get::<T>` undoes that:

| You bind | SQLite stores | You get back as |
| --- | --- | --- |
| `bool` | Integer `0` or `1` | `Value::I64`. `get::<bool>` reads `0` and `1` |
| Integers | Integer | `Value::I64` |
| `f64` | Real | `Value::F64` |
| `String` | Text | `Value::Text` |
| `Vec<u8>` | Blob | `Value::Bytes` |
| `serde_json::Value` (`json`) | Text, the JSON document | `Value::Text`. `get::<serde_json::Value>` parses it |
| `uuid::Uuid` (`uuid`) | A 16-byte blob | `Value::Bytes`. `get::<Uuid>` reads the 16 bytes, or a UUID in text |
| `jiff::civil::Date`, `Time`, `DateTime` (`jiff`) | ISO 8601 text | `Value::Text`. `get` parses it |
| `jiff::Timestamp` (`jiff`) | RFC 3339 text in UTC | `Value::Text`. `get` parses it |

```rust
use jiff::civil::date;
use kiseri::Kiseri;
use kiseri_sqlite::{SqliteDialect, SqliteDriver};
use serde_json::json;
use uuid::Uuid;

let driver = SqliteDriver::in_memory()?;
run_statement(
    &driver,
    "create table letter (id integer primary key, body text, owl blob, written_on text, delivered_at text, read integer)",
)
.await?;
let db = Kiseri::new(SqliteDialect::new(driver));

let owl = Uuid::parse_str("6f1b9c3e-2a4d-4c8e-9b1a-5d7e8f0a1b2c").unwrap();
let delivered_at: jiff::Timestamp = "1991-07-31T07:30:05Z".parse().unwrap();
db.insert_into("letter")
    .values([
        ("body", json!({"to": "Harry Potter", "from": "Hogwarts"}).into()),
        ("owl", owl.into()),
        ("written_on", date(1991, 7, 30).into()),
        ("delivered_at", delivered_at.into()),
        ("read", true.into()),
    ])
    .execute_result()
    .await?;

let redelivered_at: jiff::Timestamp = "1991-07-31T08:00:00Z".parse().unwrap();
db.update_table("letter")
    .set("delivered_at", redelivered_at)
    .and_where("owl", "=", owl)
    .execute_result()
    .await?;

let letter = db
    .select_from("letter")
    .select_all()
    .and_where("owl", "=", owl)
    .and_where("written_on", "<", date(1991, 8, 1))
    .execute_take_first_or_throw()
    .await?;
println!("{:?}", letter.values());
println!("{}", letter.get::<serde_json::Value>("body")?["to"]);
println!("{}", letter.get::<Uuid>("owl")?);
println!("{}", letter.get::<jiff::civil::Date>("written_on")?);
println!("{}", letter.get::<jiff::Timestamp>("delivered_at")?);
println!("{}", letter.get::<bool>("read")?);
```

```text
[I64(1), Text("{\"from\":\"Hogwarts\",\"to\":\"Harry Potter\"}"), Bytes([111, 27, 156, 62, 42, 77, 76, 142, 155, 26, 93, 126, 143, 10, 27, 44]), Text("1991-07-30"), Text("1991-07-31T08:00:00Z"), I64(1)]
"Harry Potter"
6f1b9c3e-2a4d-4c8e-9b1a-5d7e8f0a1b2c
1991-07-30
1991-07-31T08:00:00Z
true
```

The feature types also work as operands of `and_where`, `having`, `set`, and `sql::val`, as the update and the select above show: `.and_where("owl", "=", owl)` binds the UUID as a parameter. `values` takes `Value`s, which is why the insert converts with `.into()`.

This snippet needs the `json`, `uuid`, and `jiff` features of `kiseri` and of `kiseri-sqlite`, plus the `serde_json`, `uuid`, and `jiff` crates. [Installation](/guide/installation#features) lists the features. Without a feature, the matching `Value` variant does not exist.

## Cancellation and transactions on SQLite

A transaction starts with a plain `begin`. When a query's future or stream is dropped in the middle, `CancelQuery` and `KillSession` both interrupt the statement (SQLite has no session to kill), and `IgnoreQuery` lets it finish. SQLite rolls back an interrupted write, and the whole transaction when the write ran inside one. See [Cancellation](/guide/operations/cancellation).
