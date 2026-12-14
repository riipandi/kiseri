---
title: Drivers
description: The SQLite and Postgres drivers: how to open them, what runs where, how values are stored and bound, and which features they take.
---

# Drivers

:::warning Unreleased
Both drivers work in the repository. Nothing is released yet, and names can change before v0.1.0. See [Installation](/guide/installation#try-the-library).
:::

A driver runs the SQL that a dialect compiles. You build a driver, give it to the dialect (`SqliteDialect::new(driver)` or `PostgresDialect::new(driver)`), and give the dialect to `Kiseri::new`. Each database has one crate that holds both its dialect and its driver, so `use kiseri_sqlite::{SqliteDialect, SqliteDriver};` is all the imports you need.

| Database | Crate | Built on | Status |
| --- | --- | --- | --- |
| SQLite | `kiseri-sqlite` | `rusqlite`, with bundled SQLite | Works |
| Postgres | `kiseri-postgres` | `tokio-postgres` and a `deadpool-postgres` pool | Works |
| Turso (embedded) | `kiseri-turso` | `turso` | Planned: no API yet |
| Turso Cloud (remote) | `kiseri-libsql` | `libsql` | Planned: no API yet |

Turso and libSQL come after SQLite and Postgres are complete. They will take the SQLite dialect from `kiseri-sqlite` without its driver.

## Compile-only use without the driver

The driver is the default Cargo feature `driver` of `kiseri-sqlite` and `kiseri-postgres`. With `default-features = false` a crate is the dialect alone: it compiles SQL through `SqliteDialect::compile_only()` or `PostgresDialect::compile_only()` and builds neither `rusqlite` (a C library) nor `tokio-postgres` and `deadpool-postgres`. Use it when you only need the SQL text, or when you write a driver of your own for the same database.

```toml
[dependencies]
kiseri = { path = "../kiseri/crates/kiseri" }
kiseri-postgres = { path = "../kiseri/crates/kiseri-postgres", default-features = false }
```

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());
let query = db.select_from("wizard").select_all().and_where("house_id", "=", 1).compile()?;
assert_eq!(query.sql, r#"select * from "wizard" where "house_id" = $1"#);
```

The `json`, `uuid`, and `jiff` features work with or without `driver`.

## SQLite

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

### One connection on its own thread

`rusqlite` is synchronous, so the driver keeps its one connection on a dedicated thread (named `kiseri-sqlite`) and sends it commands. A query's future waits for the reply without blocking your async executor, and the crate needs no async runtime: any executor works, and so does a hand-written `block_on`.

There is one connection, so a second caller waits for it. When the acquire timeout passes first, the caller gets `Error::ConnectionBusy`. The connection is free again as soon as the value that holds it is dropped, including a query future that was cancelled in the middle. This is why the outer `Kiseri` used [inside a transaction](/guide/transactions#the-outer-instance-inside-a-transaction) returns `ConnectionBusy` instead of hanging.

A write returns its `insert_id` (`last_insert_rowid`) and its row count (`changes`) in the [result summary](/guide/running-queries#write-results). SQLite ignores the isolation level and the access mode of a transaction.

### How SQLite stores values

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

### Cancellation and transactions on SQLite

A transaction starts with a plain `begin`. When a query's future or stream is dropped in the middle, `CancelQuery` and `KillSession` both interrupt the statement (SQLite has no session to kill), and `IgnoreQuery` lets it finish. SQLite rolls back an interrupted write, and the whole transaction when the write ran inside one. See [Cancellation](/guide/cancellation).

## Postgres

`PostgresDriver` runs on `tokio-postgres` with a `deadpool-postgres` pool, and it needs the tokio runtime.

### Connect

`PostgresDriver::connect(url)` builds a pool from a connection URL, or from the key-value form that `tokio-postgres` accepts:

```rust
use kiseri::Kiseri;
use kiseri_postgres::{PostgresDialect, PostgresDriver};

let driver = PostgresDriver::connect("postgres://hermione:crookshanks@db.example.com:5432/hogwarts")?;
let db = Kiseri::new(PostgresDialect::new(driver));
```

Two things to know about `connect`:

- **It is lazy.** The pool opens connections on first use, so a wrong host or password fails the first query, not this call. An unreachable host is an `Error::Driver`.
- **It has no TLS.** Every query and result crosses the network in the clear. Use `connect` for a local or otherwise trusted network.

A query waits at most five seconds for a free connection and then fails with `Error::ConnectionBusy`. Opening a new connection and recycling an old one have the same five-second limit, and those failures are `Error::Driver`.

### TLS and other pool settings

For TLS, another pool size, or other timeouts, build a `deadpool_postgres::Pool` yourself and pass it to `PostgresDriver::from_pool`. The connector you give `Manager::new` is where TLS comes from. This one uses the `native-tls` and `postgres-native-tls` crates; any connector that `tokio-postgres` accepts works the same way:

```rust
use std::time::Duration;

use deadpool_postgres::tokio_postgres::Config;
use deadpool_postgres::{Manager, Pool, Runtime};
use kiseri::Kiseri;
use kiseri_postgres::{PostgresDialect, PostgresDriver};
use postgres_native_tls::MakeTlsConnector;

let connector = native_tls::TlsConnector::builder().build().unwrap();
let config: Config = "postgres://hermione:crookshanks@db.example.com:5432/hogwarts?sslmode=require"
    .parse()
    .unwrap();
let pool = Pool::builder(Manager::new(config, MakeTlsConnector::new(connector)))
    .max_size(16)
    .runtime(Runtime::Tokio1)
    .wait_timeout(Some(Duration::from_secs(5)))
    .build()
    .unwrap();

let db = Kiseri::new(PostgresDialect::new(PostgresDriver::from_pool(pool)));
```

`sslmode=require` makes the connection fail when the server does not offer TLS. Without it, `tokio-postgres` uses TLS only when the server offers it. Set a wait timeout and a runtime on the pool: a pool without them makes a query wait for a free connection without limit. A `from_pool` driver cancels queries on a second connection from the same pool, so TLS applies to that connection too, with one exception for [a pool of one](/guide/cancellation#postgres).

### Binding values by server type

A parameter binds as the type the server reports for it, so one Rust value reaches several column types. A value that does not fit is an `Error::Driver` that carries the reason as its source.

| You bind | It reaches |
| --- | --- |
| `i64` and the smaller integers | `int2`, `int4`, `int8`, `oid` with a range check, `float4` and `float8` when the integer is exact, and `numeric` |
| `f64` | `float4` (when it fits), `float8`, and `numeric` |
| `String` | Every text type (`text`, `varchar`, and so on), and enums |
| `bool` | `bool` |
| `Vec<u8>` | `bytea` |
| `serde_json::Value` (`json`) | `json` and `jsonb` |
| `uuid::Uuid` (`uuid`) | `uuid` |
| `jiff::civil::Date`, `Time`, `DateTime`, `jiff::Timestamp` (`jiff`) | `date`, `time`, `timestamp`, and `timestamptz` |

Text does not bind to a `numeric` column: bind a float or an integer instead. Each `jiff` type binds to its own Postgres type only: a `Date` does not bind to `timestamptz`.

### Decoding values

Results decode in binary by column type, and every integer width reads back as `Value::I64`. A `numeric` comes back as its exact decimal text, because `Value` has no decimal type and text loses nothing. Read it with `get::<String>`.

A column type that `Value` cannot hold, such as an array, an interval, or a network address, fails the row with an `Error::Decode` that names the column.

The tables used below:

```sql
create table house (id int4 primary key, name text not null unique);
create table spell (id int8 generated always as identity primary key, name text not null, mana numeric(10, 2));
create table wizard (
  id int4 generated always as identity primary key,
  first_name text not null,
  last_name text not null,
  house_id int4 references house (id),
  age int2
);
```

```rust
use std::error::Error as _;

use kiseri::Kiseri;
use kiseri_postgres::{PostgresDialect, PostgresDriver};

let driver = PostgresDriver::connect("postgres://hermione:crookshanks@db.example.com:5432/hogwarts")?;
run_statement(&driver, "create table house (id int4 primary key, name text not null unique)").await?;
run_statement(
    &driver,
    "create table wizard (id int4 generated always as identity primary key, first_name text not null, last_name text not null, house_id int4 references house (id), age int2)",
)
.await?;
run_statement(
    &driver,
    "create table spell (id int8 generated always as identity primary key, name text not null, mana numeric(10, 2))",
)
.await?;
let db = Kiseri::new(PostgresDialect::new(driver));

db.insert_into("house").values([("id", 1.into()), ("name", "Gryffindor".into())]).execute_result().await?;
let harry = db
    .insert_into("wizard")
    .values([("first_name", "Harry".into()), ("last_name", "Potter".into()), ("house_id", 1.into()), ("age", 17.into())])
    .returning(["id", "age"])
    .execute_take_first_or_throw()
    .await?;
println!("{:?}", harry.values());

let error = db.update_table("wizard").set("age", 40_000).execute_result().await.unwrap_err();
println!("{error}");
println!("{}", error.source().and_then(|source| source.source()).unwrap());

db.insert_into("spell").values([("name", "Expecto Patronum".into()), ("mana", 12.5.into())]).execute_result().await?;
db.insert_into("spell").values([("name", "Lumos".into()), ("mana", 2.into())]).execute_result().await?;
let spells = db.select_from("spell").select(["name", "mana"]).order_by("id").execute().await?;
for spell in &spells {
    println!("{}: {}", spell.get::<String>("name")?, spell.get::<String>("mana")?);
}

let result = db.insert_into("spell").values([("name", "Alohomora".into())]).execute_result().await?;
println!("{result:?}");
```

```text
[I64(1), I64(17)]
driver error: error serializing parameter 0
integer out of range for `int2`
Expecto Patronum: 12.50
Lumos: 2.00
InsertResult { insert_id: None, num_inserted_or_updated_rows: Some(1) }
```

### Postgres types with features

With the `json`, `uuid`, and `jiff` features on `kiseri-postgres`, those `Value` variants bind to and decode from the native types, so a `jsonb` column reads as `Value::Json` and a `timestamptz` as `Value::Timestamp`:

```rust
use jiff::civil::date;
use kiseri::Kiseri;
use kiseri_postgres::{PostgresDialect, PostgresDriver};
use serde_json::json;
use uuid::Uuid;

let driver = PostgresDriver::connect("postgres://hermione:crookshanks@db.example.com:5432/hogwarts")?;
run_statement(
    &driver,
    "create table letter (id int4 primary key, body jsonb, owl uuid, written_on date, delivered_at timestamptz, read bool)",
)
.await?;
let db = Kiseri::new(PostgresDialect::new(driver));

let owl = Uuid::parse_str("6f1b9c3e-2a4d-4c8e-9b1a-5d7e8f0a1b2c").unwrap();
let delivered_at: jiff::Timestamp = "1991-07-31T07:30:05Z".parse().unwrap();
db.insert_into("letter")
    .values([
        ("id", 1.into()),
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
println!("{}", letter.get::<jiff::Timestamp>("delivered_at")?);
```

```text
[I64(1), Json(Object {"from": String("Hogwarts"), "to": String("Harry Potter")}), Uuid(6f1b9c3e-2a4d-4c8e-9b1a-5d7e8f0a1b2c), Date(1991-07-30), Timestamp(1991-07-31T08:00:00Z), Bool(true)]
1991-07-31T08:00:00Z
```

### Transactions and cancellation on Postgres

Transactions take an isolation level and an access mode: see [Transactions](/guide/transactions#isolation-level-and-access-mode-postgres). A transaction dropped before it ends goes to a task that rolls it back before the pool hands its connection out again. Cancellation runs a `pg_cancel_backend` or `pg_terminate_backend` call on a second pooled connection: see [Cancellation](/guide/cancellation).

Server errors come back as `Error::Database` with a [kind](/guide/errors#databaseerror) matched by SQLSTATE, plus the constraint and table the server names. `kiseri_postgres::PostgresError` gives the rest of the server's fields.
