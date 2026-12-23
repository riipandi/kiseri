---
title: Postgres driver
description: Connect to Postgres, choose a runtime and the pool settings, turn on TLS, and see how values bind and decode.
---

# Postgres driver

`PostgresDriver` runs on `tokio-postgres`, with a connection pool of its own. It takes every async runtime service from a `Runtime` value that you choose: spawning a task, sleeping, and opening a socket. Tokio and smol come with the crate, behind features, and any other runtime can implement the trait. The Postgres driver does not need a tokio runtime in the process unless you pick tokio.

## Supported versions

Kiseri supports Postgres 17 and newer, and CI runs its Postgres suite on 17, 18, and 19. The window is the current stable major and at most three majors back, and never below 17, so it moves up when a new major comes out. An older server may work for plain queries, but it is not tested, and `merge_into` with `returning` fails on it.

## Connect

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

## Choose a runtime and the pool settings

`PostgresDriver::builder(url)` returns a `PostgresDriverBuilder`. `connect(url)` is the same as `builder(url).runtime(TokioRuntime::new()).build()`.

| Method | Sets | Default |
| --- | --- | --- |
| `runtime(runtime)` | The `Runtime` that spawns tasks, times waits, and opens sockets. Required, unless you use `connect` | None |
| `max_size(n)` | The most connections the pool holds open. At least one | Two per logical CPU |
| `wait_timeout(duration)` | How long a query waits for a free connection before it fails with `Error::ConnectionBusy` | 5 seconds |
| `connect_timeout(duration)` | How long one attempt to open a connection to one host takes, name lookup, TLS, and login included | 5 seconds |
| `statement_cache_size(n)` | How many prepared statements each connection keeps. `0` turns the cache off | 100 |
| `health_check_after(duration)` | How long a connection sits idle before the next checkout tests it with an empty query. `None` never tests | 30 seconds |
| `transaction_pooler(bool)` | Whether the server is a [pooler in transaction mode](#transaction-pooler) | Off, except for a pooled [Neon](/guide/drivers/official/neon) host with the `neon` feature |
| `tls(connector)` | The TLS connector. Needs the `tls` feature | No TLS, except for a [Neon](/guide/drivers/official/neon) host with the `neon` feature |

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

## Prepared statements

Each pooled connection keeps the statements it prepared, by SQL text, so a statement that runs again skips the prepare round trip. On a local server a repeated select took 147 to 188 microseconds with the cache and 296 to 310 without it. When the cache is full, the statement used least recently is closed on the server, so a connection never holds more than `statement_cache_size` of them. Turn the cache off with `statement_cache_size(0)` only for a pooler that does not track prepared statements: PgBouncer before 1.21, or with `max_prepared_statements = 0`.

A schema change can make the server refuse a cached statement: `select *` on a table that gained a column fails with SQLSTATE `0A000` ("cached plan must not change result type"). The driver drops that statement from the cache and, for a query outside a transaction, prepares it again and runs it once more, so the caller sees no error. Inside a transaction the failure aborts the transaction, as any failed statement does, and the next run prepares afresh. A stream returns the error too. A schema statement, or a raw statement that returns no columns, clears the cache of the connection that ran it, so a [migration](/guide/migrations) does not leave its own connection with stale statements.

## Behind a transaction pooler {#transaction-pooler}

PgBouncer with `pool_mode = transaction`, and poolers like it, give a server connection to another client after each transaction. Tell the driver when it connects to one:

```rust
use kiseri::Kiseri;
use kiseri_postgres::{PostgresDialect, PostgresDriver, TokioRuntime};

let driver = PostgresDriver::builder("postgres://hermione:crookshanks@db.example.com:6432/hogwarts")
    .runtime(TokioRuntime::new())
    .transaction_pooler(true)
    .build()?;
let db = Kiseri::new(PostgresDialect::new(driver));
```

Without the setting, dropping a query can cancel or end the query of another client, because the driver would signal a server process that serves someone else by then. With it:

- **A dropped query** is cancelled with a request that the pooler routes to that query, and the connection to the pooler is closed. `KillSession` does the same as `CancelQuery`, since the session belongs to the pooler.
- **Migrations are refused.** Every `Migrator` operation except `status` fails with `MigrationError::NoSession` before it connects, because the migration lock needs a session of its own. Run migrations on a direct connection.
- **A schema change** does not leave a query broken. The pooler shares prepared statements by their SQL text, so an outdated one would keep failing with `0A000`. The driver prepares the query again with a comment at its end. A query or a stream outside a transaction succeeds on the first call, and one inside a transaction fails once.

:::warning Name the columns of a table that may change
After another session replaces a column with one of the same type, `select *` can return the new column's values under the old name. Name the columns in the query, and the server refuses a dropped one.
:::

Session state does not survive between transactions: a temporary table, a `set`, or a session advisory lock may be gone at the next statement, also inside `Kiseri::connection`. Keep such work in one transaction, or connect to the database directly.

A pooled [Neon](/guide/drivers/official/neon) host turns the setting on by itself with the `neon` feature. For the `kiseri` command, set [`transaction_pooler`](/guide/cli/configuration#transaction-pooler) in `kiseri.toml`.

## Idle and dead connections

The TCP settings of the connection string reach the socket on both runtimes: `keepalives` (on by default; `0` turns it off), `keepalives_idle` (2 hours by default), `keepalives_interval`, `keepalives_retries`, and `tcp_user_timeout` (Linux and Android only). A setting the platform has no option for is skipped. A Unix socket has no TCP settings.

```text
postgres://hermione:crookshanks@db.example.com:5432/hogwarts?keepalives_idle=60&keepalives_interval=10&keepalives_retries=3
```

Keepalive does not help a connection that sits in the pool when a firewall drops its mapping, and it takes minutes to notice. So a connection that has been idle for `health_check_after` gets an empty query before the pool hands it out, and the query must be answered within the `connect_timeout`. A connection that fails the check is closed and a new one takes its place, so a link that died without a reset costs one timeout instead of a first query that hangs. The check is one round trip, and it covers a Unix socket as well. `health_check_after(None)` turns it off. The idle time is counted from the connection's last checkout, so a connection that was in use for a while may be checked once more than needed.

```rust
use std::time::Duration;

use kiseri::Kiseri;
use kiseri_postgres::{PostgresDialect, PostgresDriver, TokioRuntime};

let driver = PostgresDriver::builder("postgres://hermione:crookshanks@db.example.com:5432/hogwarts")
    .runtime(TokioRuntime::new())
    .statement_cache_size(50)
    .health_check_after(Some(Duration::from_secs(10)))
    .build()?;
let db = Kiseri::new(PostgresDialect::new(driver));
```

## Another runtime

A runtime outside the list implements `Runtime`, four methods that return boxed futures. `Socket::new` wraps the stream of your runtime if it implements tokio's `AsyncRead` and `AsyncWrite` (an adapter does that for a runtime with `futures-io` streams, and `SmolRuntime` is one). This sketch uses tokio's types where your runtime's own go:

```rust
use std::io;
use std::path::Path;
use std::time::Duration;

use kiseri::driver::BoxFuture;
use kiseri_postgres::{Runtime, Socket, TcpOptions};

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

    // Try each address the name resolves to. Turn Nagle's algorithm off, apply what you can of
    // `options` (keepalive, its idle time, interval, and retries, and the user timeout, all read
    // from the connection string), and record the peer so a cancel request goes to the server
    // that answered.
    fn connect_tcp<'a>(
        &'a self,
        host: &'a str,
        port: u16,
        options: &'a TcpOptions,
    ) -> BoxFuture<'a, io::Result<Socket>> {
        Box::pin(async move {
            let stream = tokio::net::TcpStream::connect((host, port)).await?;
            stream.set_nodelay(true)?;
            let _keepalive = (options.keepalive(), options.keepalive_idle());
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

## TLS

For a Neon database, the [`neon` feature](/guide/drivers/official/neon) brings a connector, and you can skip this section. For any other server, turn on the `tls` feature of `kiseri-postgres` and give the builder a connector from a crate that implements `tokio_postgres::tls::MakeTlsConnect` for the driver's `Socket`: `postgres-native-tls` and `tokio-postgres-rustls` both do. The feature is off by default because the connector trait lives behind `tokio-postgres`'s own `runtime` feature, which compiles tokio's `net` and `time` modules. It starts no tokio runtime, but a build without TLS keeps tokio to its I/O traits and `sync`.

```toml
kiseri-postgres = { version = "0.8", features = ["tls"] }
postgres-native-tls = "0.6"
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
- The same connector secures the cancel request that a [full pool](/guide/operations/cancellation#postgres) sends, such as a pool of one. A driver built without `tls` sends that request in the clear.

## Binding values by server type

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

## Decoding values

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

The snippet creates them with `run_statement`, the helper from [A schema to run against](/guide/running-queries#a-schema-to-run-against).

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

## Postgres types with features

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

## Transactions and cancellation on Postgres

Transactions take an isolation level and an access mode: see [Transactions](/guide/transactions/manual#isolation-level-and-access-mode-postgres-mysql-and-sql-server). A transaction dropped before it ends goes to a task that rolls it back before the pool hands its connection out again. Cancellation runs a `pg_cancel_backend` or `pg_terminate_backend` call on a second pooled connection: see [Cancellation](/guide/operations/cancellation).

Server errors come back as `Error::Database` with a [kind](/guide/operations/errors#databaseerror) matched by SQLSTATE, plus the constraint and table the server names. `kiseri_postgres::PostgresError` gives the rest of the server's fields.
