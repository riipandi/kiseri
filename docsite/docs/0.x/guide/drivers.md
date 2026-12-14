---
title: Drivers
description: "The SQLite and Postgres drivers: how to open them, what runs where, how values are stored and bound, and which features they take."
---

# Drivers

:::warning Unreleased
Both drivers work in the repository. Nothing is released yet, and names can change before v0.1.0. See [Installation](/guide/installation#try-the-library).
:::

A driver runs the SQL that a dialect compiles. You build a driver, give it to the dialect (`SqliteDialect::new(driver)` or `PostgresDialect::new(driver)`), and give the dialect to `Kiseri::new`. Each database has one crate that holds both its dialect and its driver, so `use kiseri_sqlite::{SqliteDialect, SqliteDriver};` is all the imports you need.

| Database | Crate | Built on | Status |
| --- | --- | --- | --- |
| SQLite | `kiseri-sqlite` | `rusqlite`, with bundled SQLite | Works |
| Postgres | `kiseri-postgres` | `tokio-postgres`, on tokio or smol or a runtime of yours | Works |
| Turso (embedded) | `kiseri-turso` | `turso` | Planned: no API yet |
| Turso Cloud (remote) | `kiseri-libsql` | `libsql` | Planned: no API yet |

Turso and libSQL come after SQLite and Postgres are complete. They will take the SQLite dialect from `kiseri-sqlite` without its driver.

## Compile-only use without the driver

The driver is the default Cargo feature `driver` of `kiseri-sqlite` and `kiseri-postgres`. With `default-features = false` a crate is the dialect alone: it compiles SQL through `SqliteDialect::compile_only()` or `PostgresDialect::compile_only()` and builds neither `rusqlite` (a C library) nor `tokio-postgres` and its pool. Use it when you only need the SQL text, or when you write a driver of your own for the same database.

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

`PostgresDriver` runs on `tokio-postgres`, with a connection pool of its own. It takes every async runtime service from a `Runtime` value that you choose: spawning a task, sleeping, and opening a socket. Tokio and smol come with the crate, behind features, and any other runtime can implement the trait. The Postgres driver does not need a tokio runtime in the process unless you pick tokio.

### Connect

`PostgresDriver::connect(url)` builds a pool on tokio from a connection URL, or from the key-value form that `tokio-postgres` accepts. It needs the `runtime-tokio` feature, which is on by default, and a tokio runtime to run on:

```rust
use kiseri::Kiseri;
use kiseri_postgres::{PostgresDialect, PostgresDriver};

let driver = PostgresDriver::connect("postgres://hermione:crookshanks@db.example.com:5432/hogwarts")?;
let db = Kiseri::new(PostgresDialect::new(driver));
```

Two things to know about `connect`:

- **It is lazy.** The pool opens connections on first use, so a wrong host or password fails the first query, not this call. An unreachable host is an `Error::Driver`.
- **It has no TLS.** Every query and result crosses the network in the clear. Use `connect` for a local or otherwise trusted network, and the builder below for anything else.

### Choose a runtime and the pool settings

`PostgresDriver::builder(url)` returns a `PostgresDriverBuilder`. `connect(url)` is the same as `builder(url).runtime(TokioRuntime::new()).build()`.

| Method | Sets | Default |
| --- | --- | --- |
| `runtime(runtime)` | The `Runtime` that spawns tasks, times waits, and opens sockets. Required, unless you use `connect` | None |
| `max_size(n)` | The most connections the pool holds open. At least one | Four per CPU |
| `wait_timeout(duration)` | How long a query waits for a free connection before it fails with `Error::ConnectionBusy` | 5 seconds |
| `connect_timeout(duration)` | How long one attempt to open a connection to one host takes, name lookup, TLS, and login included | 5 seconds |
| `tls(connector)` | The TLS connector. Needs the `tls` feature | No TLS |

`build()` returns `Error::Driver` when the URL does not parse, no runtime was set, or `max_size` is zero.

The two timeouts are always a bounded `Duration`. There is no way to wait for ever: a pool that is stuck fails its callers instead of hanging them.

On tokio, with the pool and the timeouts set:

```rust
use std::time::Duration;

use kiseri::Kiseri;
use kiseri_postgres::{PostgresDialect, PostgresDriver, TokioRuntime};

let driver = PostgresDriver::builder("postgres://hermione:crookshanks@db.example.com:5432/hogwarts")
    .runtime(TokioRuntime::new())
    .max_size(16)
    .wait_timeout(Duration::from_secs(2))
    .connect_timeout(Duration::from_secs(10))
    .build()?;
let db = Kiseri::new(PostgresDialect::new(driver));
```

`TokioRuntime::new()` remembers the tokio runtime that is current when you call it, so a transaction dropped on another thread still gets its rollback. Build the driver inside the runtime, or pass a handle with `TokioRuntime::from_handle`.

On smol, turn on `runtime-smol` and pick `SmolRuntime`. It needs no tokio runtime: it runs on `async-io` and gives each background task a thread of its own. This one runs on `async_io::block_on`:

```rust
use kiseri::Kiseri;
use kiseri_postgres::{PostgresDialect, PostgresDriver, SmolRuntime};

let driver = PostgresDriver::builder("postgres://hermione:crookshanks@db.example.com:5432/hogwarts")
    .runtime(SmolRuntime::new())
    .build()?;
let db = Kiseri::new(PostgresDialect::new(driver));
let houses = async_io::block_on(db.select_from("house").select("name").execute())?;
```

The conformance suite that checks the driver's behavior runs on both runtimes, so a query, a transaction, a cancellation, and a migration behave the same on each.

### Another runtime

A runtime outside the list implements `Runtime`, four methods that return boxed futures. `Socket::new` wraps the stream of your runtime if it implements tokio's `AsyncRead` and `AsyncWrite` (an adapter does that for a runtime with `futures-io` streams, and `SmolRuntime` is one). This sketch uses tokio's types where your runtime's own go:

```rust
use std::io;
use std::path::Path;
use std::time::Duration;

use kiseri::driver::BoxFuture;
use kiseri_postgres::{Runtime, Socket};

#[derive(Debug)]
struct Owlery;

impl Runtime for Owlery {
    // Run a background task, here a connection's I/O. Drop it if you cannot: the driver closes a
    // connection whose cleanup task never ran.
    fn spawn(&self, task: BoxFuture<'static, ()>) {
        tokio::spawn(task);
    }

    // The driver races this against a connection attempt and against the wait for a free connection.
    fn sleep(&self, duration: Duration) -> BoxFuture<'static, ()> {
        Box::pin(tokio::time::sleep(duration))
    }

    // Try each address the name resolves to. Turn Nagle's algorithm off, and record the peer so
    // a cancel request goes to the server that answered.
    fn connect_tcp<'a>(&'a self, host: &'a str, port: u16) -> BoxFuture<'a, io::Result<Socket>> {
        Box::pin(async move {
            let stream = tokio::net::TcpStream::connect((host, port)).await?;
            stream.set_nodelay(true)?;
            let peer = stream.peer_addr()?;
            Ok(Socket::new(stream).with_peer_addr(peer))
        })
    }

    // Return `io::ErrorKind::Unsupported` where you have no Unix sockets.
    fn connect_unix<'a>(&'a self, path: &'a Path) -> BoxFuture<'a, io::Result<Socket>> {
        Box::pin(async move { Ok(Socket::new(tokio::net::UnixStream::connect(path).await?)) })
    }
}
```

Then `PostgresDriver::builder(url).runtime(Owlery).build()?`. The driver holds the runtime as `Arc<dyn Runtime>`, so it needs to be `Send + Sync + 'static`.

### TLS

Turn on the `tls` feature of `kiseri-postgres` and give the builder a connector from a crate that implements `tokio_postgres::tls::MakeTlsConnect` for the driver's `Socket`: `postgres-native-tls` and `tokio-postgres-rustls` both do. The feature is off by default because the connector trait lives behind `tokio-postgres`'s own `runtime` feature, which compiles tokio's `net` and `time` modules. It starts no tokio runtime, but a build without TLS keeps tokio to its I/O traits and `sync`.

```toml
kiseri-postgres = { path = "../kiseri/crates/kiseri-postgres", features = ["tls"] }
postgres-native-tls = "0.5"
native-tls = "0.2"
```

This one uses `native-tls` and `postgres-native-tls`:

```rust
use kiseri::Kiseri;
use kiseri_postgres::{PostgresDialect, PostgresDriver, TokioRuntime};
use postgres_native_tls::MakeTlsConnector;

let connector = native_tls::TlsConnector::builder().build().unwrap();
let driver = PostgresDriver::builder(
    "postgres://hermione:crookshanks@db.example.com:5432/hogwarts?sslmode=require",
)
.runtime(TokioRuntime::new())
.tls(MakeTlsConnector::new(connector))
.build()?;
let db = Kiseri::new(PostgresDialect::new(driver));
```

- **Set `sslmode=require`.** The default mode is `prefer`, which uses TLS only when the server offers it. A server that answers "no" to the TLS request, or a machine in the middle that answers for it, makes the driver go on in the clear, and nothing fails. With `require`, a server without TLS is an error. The connector decides how strictly the certificate is checked (the host name, the trusted roots).
- The connector is asked for a TLS session with the `host` of the connection string, also when `hostaddr` gives the address to dial, so a certificate is checked against the name.
- The same connector secures the cancel request that a [pool of one](/guide/cancellation#postgres) sends. A driver built without `tls` sends that request in the clear.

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
