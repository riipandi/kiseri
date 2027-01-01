# kiseri-sqlite

Run [Kiseri](https://crates.io/crates/kiseri) on SQLite, in a file or in memory. It brings the SQLite dialect and a driver built on [`rusqlite`](https://crates.io/crates/rusqlite) with a bundled SQLite, and it needs no async runtime.

> **Status:** v0.11.0, in early and active development. It is usable, and its tests run against real SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, SQL Server, and ClickHouse databases, but it has not been proven in production yet.

## Install

```sh
cargo add kiseri kiseri-sqlite
```

## Quick usage

```rust
use kiseri::Kiseri;
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

let db = Kiseri::new(SqliteDialect::new(SqliteDriver::open("hogwarts.db")?));
let gryffindor = db
    .select_from("wizard")
    .select(["first_name", "last_name"])
    .and_where("house_id", "=", 1)
    .execute()
    .await?;
```

`SqliteDriver::in_memory()` opens a private in-memory database.

## What you can rely on

- Queries run on a thread of their own, so SQLite never blocks your async code and any executor works. See the [SQLite driver guide](https://riipandi.github.io/kiseri/guide/drivers/official/sqlite).
- Transactions and savepoints roll back on their own when you drop them before they end. See [transactions](https://riipandi.github.io/kiseri/guide/transactions).
- Large results stream in small chunks, and a query you drop is interrupted. See [streaming](https://riipandi.github.io/kiseri/guide/running-queries/streams) and [cancellation](https://riipandi.github.io/kiseri/guide/operations/cancellation).
- The driver holds one connection, so a second caller waits its turn and fails after five seconds by default.

## Features

- `driver` (default): the driver. Turn it off to get the dialect alone, with no C library to build.
- `json`, `uuid`, `jiff`: store JSON, UUID, and date and time values.

```toml
# The dialect alone, for compile-only use:
kiseri-sqlite = { version = "0.9", default-features = false }
```

## Learn more

- The [SQLite driver guide](https://riipandi.github.io/kiseri/guide/drivers/official/sqlite) and the [Kiseri docs](https://riipandi.github.io/kiseri/).
- [API reference](https://docs.rs/kiseri-sqlite) on docs.rs.
- Sixteen runnable [examples](https://github.com/riipandi/kiseri/tree/main/examples) go from a first query to joins, transactions, migrations, and streaming.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
