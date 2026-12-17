# kiseri-sqlite

The SQLite dialect for [Kiseri](https://crates.io/crates/kiseri), and its driver, built on [`rusqlite`](https://crates.io/crates/rusqlite) with a bundled SQLite.

> **Status:** v0.1.0, the first release, in early and active development. It is usable, and its tests run against real SQLite and Postgres databases, but it has not been proven in production yet.

## Install

```sh
cargo add kiseri kiseri-sqlite
```

## Usage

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

## What it holds

- The SQLite dialect: `SqliteDialect`, its query compiler (`SqliteQueryCompiler`, with `?` placeholders), adapter (`SqliteAdapter`), and introspector (`SqliteIntrospector`). `SqliteDialect::compile_only()` compiles queries without a driver.
- `SqliteDriver`, which runs queries against a SQLite file or an in-memory database. It holds one connection on a dedicated thread, so the synchronous `rusqlite` calls never block your async runtime, and no async runtime is required. A second caller waits for the connection and gets `Error::ConnectionBusy` after the acquire timeout (`SqliteDriver::acquire_timeout`, 5 seconds by default).
- Results with the rows, `insert_id` (`last_insert_rowid`), and `num_affected_rows` (`changes`). A constraint failure is `Error::Database` with a `DatabaseErrorKind` of unique, foreign key, not null, or check violation.
- Row streaming in chunks through a bounded buffer.
- Transactions and savepoints through `Kiseri::transaction` and `Kiseri::start_transaction`. SQLite ignores the isolation level and access mode, as Kysely does. A transaction dropped before it ends is rolled back before the connection is used again, and the outer `Kiseri` used inside a transaction returns `Error::ConnectionBusy` after the acquire timeout instead of hanging.
- Cancellation: a query whose future or stream is dropped mid-flight is interrupted with `InterruptHandle::interrupt` (`CancelQuery`, the default, and `KillSession`, which SQLite treats the same), or left to finish (`IgnoreQuery`).

## Features

- `driver` (default): `SqliteDriver` and the `rusqlite` it wraps. `default-features = false` leaves the dialect alone, with no C library to build, for compile-only use and for the driver crate of another SQLite-family database.
- `json`, `uuid`, `jiff`: forward to `kiseri`, and store JSON as text, a UUID as a 16-byte blob, dates and times as ISO 8601 text, and timestamps as RFC 3339 text in UTC.

```toml
# The dialect alone, for compile-only use:
kiseri-sqlite = { version = "0.1", default-features = false }
```

## Documentation

- [SQLite driver guide](https://riipandi.github.io/kiseri/guide/drivers/official/sqlite) and the [Guide](https://riipandi.github.io/kiseri/guide/introduction).
- [API reference](https://docs.rs/kiseri-sqlite), built with every feature.
- Sixteen runnable [examples](https://github.com/riipandi/kiseri/tree/main/examples) go from a first query to joins, transactions, raw SQL, migrations, and streaming. Run one from a checkout with `cargo run -p example-sqlite-basic`.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
