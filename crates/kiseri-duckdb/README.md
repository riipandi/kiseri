# kiseri-duckdb

Run [Kiseri](https://crates.io/crates/kiseri) on DuckDB. This crate brings the DuckDB dialect: the query compiler, the adapter, and the introspector.

> **Status:** in development for v0.6.0, not published yet.

## What the dialect does

- Writes the SQL DuckDB reads: `"` around identifiers and `$1, $2, ...` placeholders.
- Refuses at `compile()` what DuckDB cannot run: row locks, `between symmetric`, `on conflict on constraint`, partial indexes, `deferrable`, auto-increment and identity columns, `stored` generated columns, foreign-key actions that change rows, the MySQL write forms, and `insert or abort`, `or fail`, and `or rollback`.
- Writes a JSON reference in parentheses, because DuckDB binds `->` looser than `=`.
- Refuses savepoints and isolation levels before any SQL, since DuckDB has neither.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
