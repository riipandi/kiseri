# kiseri-libsql

The libSQL driver for [Kiseri](https://crates.io/crates/kiseri), built on [`libsql`](https://crates.io/crates/libsql). It runs queries on a remote libSQL database, a `libsql-server` (`sqld`) or a database on Turso Cloud, over HTTP. It needs a tokio runtime.

> **Status:** early development (v0.2.0 is the first release of this crate). It pins `libsql` to the exact version `=0.10.0` and uses only its `remote` mode. Its tests run against a real `libsql-server`, but it has not been proven in production.

## Usage

Queries compile with the SQLite compiler, which this crate builds without `rusqlite`, so one dependency is enough.

```toml
[dependencies]
kiseri = "0.2"
kiseri-libsql = "0.2"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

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

`LibsqlDriver::builder(url)` sets the token and the pool; `connect(url, token)` takes the defaults. A token may be empty for a server that checks none.

For `https://` and `libsql://` (Turso Cloud), the crate brings no TLS stack, because the one `libsql` 0.10.0 ships is old. Build the `libsql::Database` with a TLS connector you choose, such as `hyper-rustls` over `hyper` 0.14, and pass it in with `LibsqlDriver::with_database(database)`. That is also how a namespace reaches the driver.

## What it holds

- `LibsqlDriver`, with a bounded pool of connections of its own: `max_size` (4 by default), `wait_timeout` (5 seconds, then `Error::ConnectionBusy`), and `request_timeout` (30 seconds, a read's rows included; `libsql` sets none).
- Results with the rows, `insert_id` (`last_insert_rowid`, for a statement with no columns), and `num_affected_rows`. A constraint failure is `Error::Database` with a `DatabaseErrorKind` of unique, foreign key, not null, or check violation. The server sends only the primary result code, so `DatabaseError::code()` is always `None`, and the kind is read from the message.
- Row streaming in chunks, from the server's cursor.
- Transactions and savepoints through `Kiseri::transaction` and `Kiseri::start_transaction`. The isolation level and access mode are ignored. The server ends a transaction that sits idle (its stream expires after 10 seconds, and another connection that wants the write lock can end one older than 5 seconds): the next call returns `Error::TransactionAborted`.
- Migrations, serialized across processes by a lock row: the adapter creates `kiseri_migration_lock` (one row), keeps it as a 60 second lease: a conditional `update` takes it and records a per-run owner (`locked_by`), the migrator renews it as the first statement of every migration inside its transaction (`MigrationError::LockLost` stops a run whose lock was taken over), a waiter reads and retries after a pause that grows from 250 ms to 2 s for an hour at most (`MigrationError::LockTimeout`), and the release frees the lock only while its run still owns it. A run that dies leaves a lock that the next run takes over after 60 seconds; to free it at once, run `update kiseri_migration_lock set locked_at = 0`. There is no heartbeat (the server rolls back a transaction older than 5 seconds when another connection writes), so a migration that runs longer than the lease while another migrator waits can be taken over and rolled back.
- Health: a pooled connection idle for 9 seconds is reset before use, and one whose stream the server dropped is discarded.
- Cancellation: a query whose future or stream is dropped discards its connection, and the server stops the statement when the client goes away. `CancelStrategy::IgnoreQuery` cannot let it finish.
- A refusal of a text with a second statement. `libsql` runs the first statement and drops the rest without an error, so the driver scans the text and fails with `Multiple statements provided`, as `kiseri-sqlite` does.

## Limits

- Every statement is an HTTP request, and a read takes two, so each call costs a round trip to the server.
- The client parses SQL before it sends it: `create temp table`, `vacuum`, and unknown `pragma`s fail, and a connection holds no state of its own.
- Only `libsql`'s remote mode: embedded and embedded-replica databases need its C build, which cannot link with `rusqlite`. For a local file, use `kiseri-sqlite` or `kiseri-turso`.

## Features

- `json`, `uuid`, `jiff`: forward to `kiseri`, and store JSON as text, a UUID as a 16-byte blob, dates and times as ISO 8601 text, and timestamps as RFC 3339 text in UTC.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
