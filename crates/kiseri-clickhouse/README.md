# kiseri-clickhouse

Run [Kiseri](https://crates.io/crates/kiseri) on ClickHouse 26.3 and 26.8. It brings the ClickHouse dialect (the query compiler, the adapter, and the introspector) and a driver built on the official [`clickhouse`](https://crates.io/crates/clickhouse) client, over HTTP. The driver runs on tokio.

> **Status:** early development (v0.9.0 is the first release of this crate). It is usable, and its tests run against real ClickHouse 26.3 and 26.8 servers, but it has not been proven in production yet. ClickHouse Cloud, clusters, and replicated tables are untested.

## Install

```sh
cargo add kiseri kiseri-clickhouse
```

TLS comes from `rustls` on `ring`. No OpenSSL is needed. The [ClickHouse driver guide](https://riipandi.github.io/kiseri/guide/drivers/official/clickhouse) has the details.

## Quick usage

```rust
use kiseri::Kiseri;
use kiseri_clickhouse::{ClickhouseDialect, ClickhouseDriver};

let driver = ClickhouseDriver::connect("clickhouse://kiseri:kiseri@localhost:8123/kiseri_test")?;
let db = Kiseri::new(ClickhouseDialect::new(driver));
let wizards = db.select_from("wizard").select_all().and_where("house_id", "=", 1).execute().await?;
```

`clickhouse://` is plain HTTP, so use it on a network you trust; `clickhouses://` is TLS. `ClickhouseDialect::compile_only()` compiles ClickHouse SQL with no driver and no connection.

## What you can rely on

- Values travel beside the SQL, never inside it: each placeholder names its type, as in `{p1:Int64}`. An `insert` of plain values sends its rows as data, in any number.
- `update` keeps one API: the compiler writes `alter table .. update`, and the driver waits until the change is applied.
- A clause that ClickHouse has no syntax for, such as `returning`, `on conflict`, or a foreign key, fails when the query compiles, not when the server rejects it. See the [limitations](https://riipandi.github.io/kiseri/guide/limitations).
- There are no transactions on ClickHouse: starting one is an error, never a silent run without a rollback.
- A null in a column that does not take one is an error. ClickHouse on its own stores the default of the column's type.
- A query you drop stops on the server: the driver sends `kill query` for it. See [cancellation](https://riipandi.github.io/kiseri/guide/operations/cancellation).
- A `Debug` output and a log never carry a password or a connection string.

## Features

- `driver` (default): the driver. Turn it off to get the dialect alone, with no client.
- `json`, `uuid`, `jiff`: store JSON, UUID, and date and time values. Arrays, maps, and tuples need `json` to be read.

```toml
# The dialect alone, for compile-only use:
kiseri-clickhouse = { version = "0.9", default-features = false }
```

## Learn more

- The [ClickHouse driver guide](https://riipandi.github.io/kiseri/guide/drivers/official/clickhouse) and the [Kiseri docs](https://riipandi.github.io/kiseri/).
- [API reference](https://docs.rs/kiseri-clickhouse) on docs.rs.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
