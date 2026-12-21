# kiseri-duckdb

Run [Kiseri](https://crates.io/crates/kiseri) on DuckDB. This crate brings the DuckDB dialect (the query compiler, the adapter, and the introspector) and, behind the default `driver` feature, a driver on `duckdb-rs` that bundles DuckDB 2.0.

> **Status:** in development for v0.6.0, not published yet.

## What the dialect does

- Writes the SQL DuckDB reads: `"` around identifiers and `$1, $2, ...` placeholders.
- Refuses at `compile()` what DuckDB cannot run: row locks, `between symmetric`, `on conflict on constraint`, partial indexes, `deferrable`, auto-increment and identity columns, `stored` generated columns, foreign-key actions that change rows, the MySQL write forms, and `insert or abort`, `or fail`, and `or rollback`.
- Writes a JSON reference in parentheses, because DuckDB binds `->` looser than `=`.
- Refuses savepoints and isolation levels before any SQL, since DuckDB has neither.

## What the driver does

- Opens a file or an in-memory database and runs every statement on one connection owned by a worker thread, with no async runtime. A second caller waits for the connection and gets `ConnectionBusy` after the acquire timeout.
- Reads a result in DuckDB's chunks as the stream is pulled, so a large result does not sit in memory.
- Refuses a text with more than one statement before DuckDB sees it, because `duckdb-rs` would run them all.
- Opens a file once per process: a second `open` of the same file fails, since two engine instances on one file lose writes.
- Turns off extension autoinstall and autoload, so a query never reaches the network.
- Starts `read only` transactions, returns `TransactionAborted` from `commit` after any error inside the transaction (DuckDB 2.0 reports success there), and cancels a dropped statement with `interrupt`.
- Reports the rows an `insert`, `update`, or `delete` changed; there is no insert id, so read a key with `returning`.
- Reads integers as `i64`, `decimal` as exact text, and dates and timestamps with the `jiff` feature. Cast a list, struct, map, or `interval` to `varchar` in the query.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
