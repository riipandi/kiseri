# kiseri-postgres

The PostgreSQL dialect for [Kiseri](https://crates.io/crates/kiseri), and its driver, built on [`tokio-postgres`](https://crates.io/crates/tokio-postgres) with a connection pool of its own. The driver runs on the async runtime you pick: tokio (the default), smol, or your own through the `Runtime` trait.

> **Status:** v0.1.0, the first release, in early and active development. It is usable, and its tests run against real SQLite and Postgres databases, but it has not been proven in production yet.

## Install

```sh
cargo add kiseri kiseri-postgres
```

## Usage

```rust
use kiseri::Kiseri;
use kiseri_postgres::{PostgresDialect, PostgresDriver};

let driver = PostgresDriver::connect("postgres://kiseri:kiseri@localhost:5432/kiseri_test")?;
let db = Kiseri::new(PostgresDialect::new(driver));
let wizards = db.select_from("wizard").select_all().and_where("house_id", "=", 1).execute().await?;
```

## What it holds

- The Postgres dialect: `PostgresDialect`, its query compiler (`PostgresQueryCompiler`, with `$1` placeholders), adapter (`PostgresAdapter`, with the migrator's advisory lock), and introspector (`PostgresIntrospector`). `PostgresDialect::compile_only()` compiles queries without a driver.
- `PostgresDriver::connect(url)` builds a pool without TLS; a query waits at most five seconds for a free connection, then fails with `Error::ConnectionBusy`. `PostgresDriver::builder(url)` sets the runtime, the pool size, the timeouts (always bounded), and, with the `tls` feature, a TLS connector.
- Parameters bind by the type the server reports: an `i64` reaches `int2`, `int4`, or `int8` with a range check, an `f64` reaches `float4`, `float8`, or `numeric`, and text reaches every text type and enums.
- Results decode in binary by column type. A `numeric` comes back as its exact decimal text. A column type with no `Value` (an array, an interval, a network address) is an `Error::Decode` naming the column: cast it to `text` in the query, or leave it out.
- Server errors map to `DatabaseError` kinds by SQLSTATE (unique, foreign key, not null, check) with the constraint and table; `PostgresError` gives the rest of the server's fields.
- `stream_query` reads a portal inside a transaction, `chunk_size` rows at a time. Inside the caller's own transaction it reads the rows as the server sends them, so it never commits that transaction.
- Transactions with the isolation level and access mode, and savepoints. A transaction dropped before it ends goes to a task that rolls it back before the pool hands the connection out again. `commit` of a transaction that an earlier error aborted returns `Error::TransactionAborted`, where Postgres would roll back without a word.
- Cancellation when a query's future or stream is dropped: `CancelQuery` (the default) runs `pg_cancel_backend` on another pooled connection and keeps the connection; `KillSession` runs `pg_terminate_backend` the same way and removes the connection from the pool; `IgnoreQuery` holds the connection until the query finishes. A pool that is full with no idle connection (always a pool of one) has no second connection to use, so there the driver sends a cancel request (secured by the builder's TLS connector, if any) and closes the connection instead of reusing it. A query cancelled by any session is `Error::Cancelled`.

## Features

- `driver` (default): `PostgresDriver` and the libraries it wraps (`tokio-postgres`, `deadpool`, tokio's I/O traits). `default-features = false` leaves the dialect alone, which builds no database client, for compile-only use.
- `runtime-tokio` (default): `TokioRuntime` and `PostgresDriver::connect(url)`.
- `runtime-smol`: `SmolRuntime`, on `async-io` and `async-net`, with no tokio runtime. Turn off the defaults and turn this on to leave tokio out; with both on, `PostgresDriverBuilder::runtime` picks one.
- `tls`: `PostgresDriverBuilder::tls(connector)`, taking a connector from `postgres-native-tls` or `tokio-postgres-rustls`. Set `sslmode=require` in the URL: the default `prefer` goes on in the clear when the server does not offer TLS.
- `json`, `uuid`, `jiff`: bind and decode those `Value` variants as the native types `json` and `jsonb`, `uuid`, `date`, `time`, `timestamp`, and `timestamptz`.

```toml
# The dialect alone, for compile-only use:
kiseri-postgres = { version = "0.1", default-features = false }
# The driver on smol, with no tokio runtime:
kiseri-postgres = { version = "0.1", default-features = false, features = ["runtime-smol"] }
```

## Documentation

- [Postgres driver guide](https://riipandi.github.io/kiseri/guide/drivers/official/postgres) and the [Guide](https://riipandi.github.io/kiseri/guide/introduction).
- [API reference](https://docs.rs/kiseri-postgres), built with every feature.
- The [`postgres-basic` example](https://github.com/riipandi/kiseri/tree/main/examples/postgres-basic) runs a transaction against your `DATABASE_URL`.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
