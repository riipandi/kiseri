# kiseri-libsql

Run [Kiseri](https://crates.io/crates/kiseri) on a remote libSQL database, a `libsql-server` or a database on Turso Cloud, over HTTP. It is built on [`libsql`](https://crates.io/crates/libsql) and needs a tokio runtime.

> **Status:** early development (v0.2.0 is the first release of this crate). It pins `libsql` to the exact version `=0.10.0` and uses only its `remote` mode. Its tests run against a real `libsql-server`, but it has not been proven in production.

## Install

Queries compile with the SQLite compiler, which this crate builds without `rusqlite`, so one dependency is enough.

```toml
[dependencies]
kiseri = "0.4"
kiseri-libsql = "0.4"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

## Quick usage

```rust
use kiseri::Kiseri;
use kiseri_libsql::{LibsqlDialect, LibsqlDriver};

let driver = LibsqlDriver::connect("http://127.0.0.1:8080", "").await?;
let db = Kiseri::new(LibsqlDialect::new(driver));
let gryffindor = db
    .select_from("wizard")
    .select(["first_name", "last_name"])
    .and_where("house_id", "=", 1)
    .execute()
    .await?;
```

`LibsqlDriver::builder(url)` sets the token and the pool; `connect(url, token)` takes the defaults. A token may be empty for a server that checks none. For `https://` and `libsql://` addresses (Turso Cloud), you bring your own TLS connector, because the one `libsql` ships is old. The driver guide shows how.

## What you can rely on

- A small pool of connections is built in, so several queries can run at once. See the [libSQL driver guide](https://riipandi.github.io/kiseri/guide/drivers/official/libsql).
- Transactions and savepoints work as on the other drivers, and large results stream in chunks. See [transactions](https://riipandi.github.io/kiseri/guide/transactions) and [streaming](https://riipandi.github.io/kiseri/guide/running-queries/streams).
- A query you drop is stopped on the server. See [cancellation](https://riipandi.github.io/kiseri/guide/operations/cancellation).
- Migrations can run from several processes at once without clashing. See [migrations](https://riipandi.github.io/kiseri/guide/migrations).

## Limits

- Every call is an HTTP request and the client parses SQL first, so each call costs a round trip, and statements such as temporary tables and vacuum are not available.
- Only remote databases work. For a local file, use `kiseri-sqlite` or `kiseri-turso`.
- The server ends a transaction that sits idle, so keep transactions short.

## Features

- `json`, `uuid`, `jiff`: store JSON, UUID, and date and time values.

## Learn more

- The [libSQL driver guide](https://riipandi.github.io/kiseri/guide/drivers/official/libsql), the [Kiseri docs](https://riipandi.github.io/kiseri/), and the [API reference](https://docs.rs/kiseri-libsql) on docs.rs.
- [Examples](https://riipandi.github.io/kiseri/guide/examples): sixteen small programs you can run from a checkout. They use SQLite and Postgres.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
