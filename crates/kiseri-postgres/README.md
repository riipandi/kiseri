# kiseri-postgres

Run [Kiseri](https://crates.io/crates/kiseri) on PostgreSQL. It brings the Postgres dialect and a driver built on [`tokio-postgres`](https://crates.io/crates/tokio-postgres) with a connection pool of its own. The driver runs on the async runtime you pick: tokio (the default), smol, or your own.

> **Status:** v0.10.0, in early and active development. It is usable, and its tests run against real SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, SQL Server, and ClickHouse databases, but it has not been proven in production yet.

## Install

```sh
cargo add kiseri kiseri-postgres
```

## Quick usage

```rust
use kiseri::Kiseri;
use kiseri_postgres::{PostgresDialect, PostgresDriver};

let driver = PostgresDriver::connect("postgres://kiseri:kiseri@localhost:5432/kiseri_test")?;
let db = Kiseri::new(PostgresDialect::new(driver));
let wizards = db.select_from("wizard").select_all().and_where("house_id", "=", 1).execute().await?;
```

## What you can rely on

- A connection pool is built in, and a query waits only a few seconds for a free connection before it fails. See the [Postgres driver guide](https://riipandi.github.io/kiseri/guide/drivers/official/postgres).
- Values and rows convert by the column type the server reports. A few types, such as arrays and intervals, need a cast to text in the query.
- Transactions support isolation levels and savepoints, and a transaction you drop is rolled back. See [transactions](https://riipandi.github.io/kiseri/guide/transactions).
- It runs behind a pooler in transaction mode, such as PgBouncer, with `transaction_pooler(true)`. Migrations need a direct connection. See [behind a transaction pooler](https://riipandi.github.io/kiseri/guide/drivers/official/postgres#transaction-pooler).
- Large results stream in chunks, and a query you drop is cancelled on the server. See [streaming](https://riipandi.github.io/kiseri/guide/running-queries/streams) and [cancellation](https://riipandi.github.io/kiseri/guide/operations/cancellation).

## Features

- `driver` (default): the driver. Turn it off to get the dialect alone, which pulls in no database client.
- `runtime-tokio` (default): runs the driver on tokio.
- `runtime-smol`: runs the driver on smol, with no tokio runtime.
- `tls`: encrypted connections through a connector you supply. Set `sslmode=require` in the URL, because the default sends plain text when the server offers no TLS.
- `neon`: for a [Neon](https://riipandi.github.io/kiseri/guide/drivers/official/neon) database. Brings verified TLS for hosts under `neon.tech` and the setting its pooled endpoint needs.
- `json`, `uuid`, `jiff`: store those values as native Postgres types.

```toml
# The dialect alone, for compile-only use:
kiseri-postgres = { version = "0.9", default-features = false }
# The driver on smol, with no tokio runtime:
kiseri-postgres = { version = "0.9", default-features = false, features = ["runtime-smol"] }
```

## Learn more

- The [Postgres driver guide](https://riipandi.github.io/kiseri/guide/drivers/official/postgres) and the [Kiseri docs](https://riipandi.github.io/kiseri/).
- [API reference](https://docs.rs/kiseri-postgres) on docs.rs.
- The [`postgres-basic` example](https://github.com/riipandi/kiseri/tree/main/examples/postgres-basic) runs a transaction against your `DATABASE_URL`.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
