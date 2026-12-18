# kiseri-turso

The Turso driver for [Kiseri](https://crates.io/crates/kiseri), built on [`turso`](https://crates.io/crates/turso), Turso's Rust rewrite of SQLite. It opens a database file or an in-memory database inside your process, with no C library to build and no async runtime.

> **Status:** early development, not yet published (v0.2.0 is the first release). The `turso` engine is itself a beta, and this crate pins it to an exact pre-release, `=0.9.0-pre.10`, the first version that can interrupt a running statement. Its tests run against real Turso databases, but it has not been proven in production.

## Usage

Queries compile with the SQLite compiler, so the dialect is `SqliteDialect` from `kiseri-sqlite`. Build that crate with `default-features = false` to leave `rusqlite` out.

```toml
[dependencies]
kiseri = "0.1"
kiseri-turso = "0.2"
kiseri-sqlite = { version = "0.1", default-features = false }
```

```rust
use kiseri::Kiseri;
use kiseri_sqlite::SqliteDialect;
use kiseri_turso::TursoDriver;

let db = Kiseri::new(SqliteDialect::new(TursoDriver::open("hogwarts.db").await?));
let gryffindor = db
    .select_from("wizard")
    .select(["first_name", "last_name"])
    .and_where("house_id", "=", 1)
    .execute()
    .await?;
```

`TursoDriver::in_memory()` opens a private in-memory database, and `TursoDriver::builder(path).build()` is the same open with a builder.

## What it holds

- `TursoDriver`, which runs queries against a Turso file or an in-memory database. It holds one connection on a dedicated thread. A statement that does no I/O never gives control back to an async executor, so only a thread of its own can be interrupted. A second caller waits for the connection and gets `Error::ConnectionBusy` after the acquire timeout (`TursoDriver::acquire_timeout`, 5 seconds by default).
- Results with the rows, `insert_id` (`last_insert_rowid`), and `num_affected_rows`. A constraint failure is `Error::Database` with a `DatabaseErrorKind` of unique, foreign key, not null, or check violation. Turso sends no result code, so `DatabaseError::code()` is always `None`, and the kind is read from the message.
- Row streaming in chunks through a bounded buffer.
- Transactions and savepoints through `Kiseri::transaction` and `Kiseri::start_transaction`. The isolation level and access mode are ignored, as in `kiseri-sqlite`. A transaction dropped before it ends is rolled back before the connection is used again. A commit after an interrupted write returns `Error::TransactionAborted`.
- Cancellation: a query whose future or stream is dropped mid-flight is stopped with `Connection::interrupt` (`CancelQuery`, the default, and `KillSession`, which an embedded database treats the same), or left to finish (`IgnoreQuery`).
- A refusal of a text with a second statement. Turso runs the first statement and drops the rest without an error, so the driver scans the text and fails with `Multiple statements provided`, as `kiseri-sqlite` does. The `begin ... end` body of a `create trigger` may hold `;`.

## Features

- `json`, `uuid`, `jiff`: forward to `kiseri`, and store JSON as text, a UUID as a 16-byte blob, dates and times as ISO 8601 text, and timestamps as RFC 3339 text in UTC.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
