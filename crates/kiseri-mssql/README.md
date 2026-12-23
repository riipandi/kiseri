# kiseri-mssql

Run [Kiseri](https://crates.io/crates/kiseri) on SQL Server 2022 and 2025. It brings the SQL Server dialect (the query compiler, the adapter, and the introspector) and a driver built on [`tiberius`](https://crates.io/crates/tiberius) with a connection pool of its own. The driver runs on tokio.

> **Status:** early development (v0.7.0 is the first release of this crate). It is usable, and its tests run against real SQL Server 2022 and 2025 servers, but it has not been proven in production yet.

## Install

```sh
cargo add kiseri kiseri-mssql
```

TLS comes from `rustls` on `aws-lc-rs`, which compiles a C library, so the build needs a C compiler. No OpenSSL is needed. The [SQL Server driver guide](https://riipandi.github.io/kiseri/guide/drivers/official/mssql) has the details.

## Quick usage

```rust
use kiseri::Kiseri;
use kiseri_mssql::{MssqlDialect, MssqlDriver};

let driver = MssqlDriver::connect("mssql://kiseri:kiseri@localhost:1433/kiseri_test?trust_server_certificate=true")?;
let db = Kiseri::new(MssqlDialect::new(driver));
let wizards = db.select_from("wizard").select_all().and_where("house_id", "=", 1).execute().await?;
```

The connection string is a `mssql://` URL or an ADO string. A certificate the system does not trust needs `trust_server_certificate=true`. `MssqlDialect::compile_only()` compiles SQL Server SQL with no driver and no connection.

## What you can rely on

- A connection pool is built in, and a query waits only a few seconds for a free connection before it fails. See the [SQL Server driver guide](https://riipandi.github.io/kiseri/guide/drivers/official/mssql).
- `limit` and `offset` keep one API: the compiler writes `offset .. rows fetch next .. rows only`, and adds an `order by` when the query has none. `returning` becomes `output inserted.<column>`. A table with an enabled trigger rejects `output`, and the guide says so.
- A clause that SQL Server cannot run, such as `on conflict`, a row lock, or `create table if not exists`, fails when the query compiles, not when the server rejects it. See the [limitations](https://riipandi.github.io/kiseri/guide/limitations).
- Transactions support isolation levels and savepoints, and a transaction you drop is rolled back. See [transactions](https://riipandi.github.io/kiseri/guide/transactions).
- A query you drop stops on the server: the driver runs `KILL` from a second connection. See [cancellation](https://riipandi.github.io/kiseri/guide/operations/cancellation).
- An error, a `Debug` output, and a log never carry a password, a connection string, or the value of a duplicate key.

## Features

- `driver` (default): the driver. Turn it off to get the dialect alone, with no client and no C code to build.
- `json`, `uuid`, `jiff`: store JSON, UUID, and date and time values.

```toml
# The dialect alone, for compile-only use:
kiseri-mssql = { version = "0.8", default-features = false }
```

## Learn more

- The [SQL Server driver guide](https://riipandi.github.io/kiseri/guide/drivers/official/mssql) and the [Kiseri docs](https://riipandi.github.io/kiseri/).
- [API reference](https://docs.rs/kiseri-mssql) on docs.rs.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.

The driver's TLS library, `aws-lc-sys`, bundles C code under ISC, Apache-2.0, MIT, and BSD-3-Clause licenses. Its package carries the texts, and `cargo deny` checks its license expression.
