# kiseri-duckdb

Run [Kiseri](https://crates.io/crates/kiseri) on DuckDB, in a file or in memory. It brings the DuckDB dialect (the query compiler, the adapter, and the introspector) and a driver built on [`duckdb`](https://crates.io/crates/duckdb) with a bundled DuckDB 2.0, and it needs no async runtime.

> **Status:** early development (v0.6.0 is the first release of this crate). It is usable, and its tests run against a real DuckDB 2.0.1 engine, but it has not been proven in production yet.

## Install

```sh
cargo add kiseri kiseri-duckdb
```

The first build compiles DuckDB from C++ source, which takes about three minutes on a cold cache and makes a large binary (about 47 MB stripped for a small program). The [DuckDB driver guide](https://riipandi.github.io/kiseri/guide/drivers/official/duckdb) says what that costs and how to keep it out of builds that do not need it.

## Quick usage

```rust
use kiseri::Kiseri;
use kiseri_duckdb::{DuckdbDialect, DuckdbDriver};

let db = Kiseri::new(DuckdbDialect::new(DuckdbDriver::open("hogwarts.duckdb")?));
let gryffindor = db
    .select_from("wizard")
    .select(["first_name", "last_name"])
    .and_where("house_id", "=", 1)
    .execute()
    .await?;
```

`DuckdbDriver::open_in_memory()` opens a private in-memory database.

## What you can rely on

- Queries run on a thread of their own, so DuckDB never blocks your async code and any executor works. See the [DuckDB driver guide](https://riipandi.github.io/kiseri/guide/drivers/official/duckdb).
- The dialect refuses what DuckDB cannot run when the query compiles, not when the engine rejects it: row locks, auto-increment and identity columns, stored generated columns, foreign-key actions that change rows, `insert or abort`, savepoints, isolation levels, and the MySQL write forms. See the [limitations](https://riipandi.github.io/kiseri/guide/limitations).
- A transaction that hit an error cannot commit: `commit` returns `TransactionAborted`, and `rollback` works. A transaction you drop is rolled back. See [transactions](https://riipandi.github.io/kiseri/guide/transactions).
- Large results stream in DuckDB's chunks, and a query you drop is interrupted. See [streaming](https://riipandi.github.io/kiseri/guide/running-queries/streams) and [cancellation](https://riipandi.github.io/kiseri/guide/operations/cancellation).
- The driver holds one connection per database, and a file opens once per process: a second `open` of the same file fails.
- Extensions are off. A query never installs or loads one, so it never reaches the network.

## Features

- `driver` (default): the driver. Turn it off to get the dialect alone, with no C++ code to build.
- `json`, `uuid`, `jiff`: store JSON, UUID, and date and time values.

```toml
# The dialect alone, for compile-only use:
kiseri-duckdb = { version = "0.7", default-features = false }
```

## Learn more

- The [DuckDB driver guide](https://riipandi.github.io/kiseri/guide/drivers/official/duckdb) and the [Kiseri docs](https://riipandi.github.io/kiseri/).
- [API reference](https://docs.rs/kiseri-duckdb) on docs.rs.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.

The crate builds DuckDB and the third-party code it bundles from source. Their licenses are reproduced in [`THIRD-PARTY-NOTICES`](https://github.com/riipandi/kiseri/blob/main/crates/kiseri-duckdb/THIRD-PARTY-NOTICES), which is part of the package.
