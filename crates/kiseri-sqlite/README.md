# kiseri-sqlite

SQLite driver for [kiseri](https://crates.io/crates/kiseri), built on [`rusqlite`](https://crates.io/crates/rusqlite).

## Usage

```rust
use kiseri::Kiseri;
use kiseri::dialect::sqlite::SqliteDialect;
use kiseri_sqlite::SqliteDriver;

let db = Kiseri::new(SqliteDialect::new(SqliteDriver::open("hogwarts.db")?));
let gryffindor = db
    .select_from("wizard")
    .select(["first_name", "last_name"])
    .where_("house_id", "=", 1)
    .execute()
    .await?;
```

`SqliteDriver::in_memory()` opens a private in-memory database.

## What it holds

- `SqliteDriver`, which runs kiseri queries against a SQLite file or an in-memory database on `rusqlite` (bundled SQLite).
- One connection on a dedicated thread, so the synchronous `rusqlite` calls never block your async runtime, and no async runtime is required. A second caller waits for the connection and gets `Error::ConnectionBusy` after the acquire timeout (`SqliteDriver::acquire_timeout`, 5 seconds by default).
- Results with the rows, `insert_id` (`last_insert_rowid`), and `num_affected_rows` (`changes`). Constraint failures come back as `Error::Database` with a `DatabaseErrorKind` of unique, foreign key, not null, or check violation.
- Row streaming in chunks through a bounded buffer.
- Cargo features `json`, `uuid`, and `jiff`, which forward to `kiseri` and store JSON as text, UUID as a 16-byte blob, dates and times as ISO 8601 text, and timestamps as RFC 3339 text in UTC.

The SQL itself is compiled by `kiseri`; this crate only executes it. Transactions and query cancellation are not wired yet.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
