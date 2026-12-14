# kiseri-sqlite

The SQLite dialect for [Kiseri](https://crates.io/crates/kiseri), and its driver, built on [`rusqlite`](https://crates.io/crates/rusqlite).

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

- The SQLite dialect: `SqliteDialect`, its query compiler (`SqliteQueryCompiler`: `?` placeholders), adapter (`SqliteAdapter`), and introspector (`SqliteIntrospector`). `SqliteDialect::compile_only()` compiles queries without a driver.
- `SqliteDriver`, which runs Kiseri queries against a SQLite file or an in-memory database on `rusqlite` (bundled SQLite).
- One connection on a dedicated thread, so the synchronous `rusqlite` calls never block your async runtime, and no async runtime is required. A second caller waits for the connection and gets `Error::ConnectionBusy` after the acquire timeout (`SqliteDriver::acquire_timeout`, 5 seconds by default).
- Results with the rows, `insert_id` (`last_insert_rowid`), and `num_affected_rows` (`changes`). Constraint failures come back as `Error::Database` with a `DatabaseErrorKind` of unique, foreign key, not null, or check violation.
- Row streaming in chunks through a bounded buffer.
- Transactions and savepoints through `Kiseri::transaction` and `Kiseri::start_transaction`. SQLite ignores the isolation level and access mode, as Kysely does. A transaction dropped before it ends is rolled back before the connection is used again, and the outer `Kiseri` used inside a transaction returns `Error::ConnectionBusy` after the acquire timeout instead of hanging.
- Cancellation: a query whose future or stream is dropped mid-flight is interrupted with `InterruptHandle::interrupt` (`CancelQuery`, the default, and `KillSession`, which SQLite treats the same), or left to finish (`IgnoreQuery`).
- Cargo features `json`, `uuid`, and `jiff`, which forward to `kiseri` and store JSON as text, UUID as a 16-byte blob, dates and times as ISO 8601 text, and timestamps as RFC 3339 text in UTC.

## Features

The `driver` feature is on by default and holds `SqliteDriver` and the `rusqlite` it wraps. `default-features = false` leaves the dialect alone, with no C library to build, for compile-only use and for a driver crate of another SQLite-family database (the Turso crates take the compiler from here).

```toml
kiseri-sqlite = { version = "0.1", default-features = false }
```

## Examples

Thirteen runnable examples in [`examples/`](https://github.com/riipandi/kiseri/tree/main/examples) go from a first query to joins, transactions, raw SQL, migrations, and streaming. Run one with `cargo run -p example-sqlite-basic`.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
