# Kiseri

A runtime-agnostic, database-agnostic SQL query builder for Rust. You build queries with method chains, Kiseri turns them into a tree, and a dialect compiles that tree to SQL with bound parameters.

> **Status:** unreleased. Builds and compiles queries, and runs them through a driver crate (`kiseri-sqlite`, `kiseri-postgres`). See the [project README](https://github.com/riipandi/kiseri#readme) for the roadmap.

## What it holds

- The query builders (`select_from`, `insert_into`, `update_table`, `delete_from`), the expression builder, and the `sql` helpers.
- The `Dialect` traits and the default query compiler. Each database has its dialect, compiler, adapter, and introspector in its driver crate: `Kiseri::new(SqliteDialect::new(driver))` runs queries; `Kiseri::new(PostgresDialect::compile_only())` and `SqliteDialect::compile_only()` only compile them.
- The execute methods (`execute`, `execute_take_first`, `execute_as`, `stream`), `Row` and `FromRow`, transactions with savepoints, and query cancellation.
- The traits a database driver implements (`Driver`, `DatabaseConnection`). This crate knows no database: add a driver crate, which brings its dialect.
- The schema builders (`create_table`, `alter_table`, `drop_table`, `create_index`, `drop_index`) and schema introspection (`db.introspection().get_tables()`).
- The `Migrator`, which runs SQL and Rust migrations in batches, with checksums, a transaction per migration, and a lock on Postgres.
- Plugins (`WithSchema`, `CamelCase`, `ParseJsonResults`, `DeduplicateJoins`) that rewrite a query before it compiles and its rows after it runs.

## Features

None is on by default. `json`, `uuid`, and `jiff` each add a `Value` variant with `From` and `FromValue` conversions; `macros` adds `#[derive(FromRow)]`, `#[derive(Table)]`, `migrations!`, and `seeds!`; `tracing` logs each executed query as an event.

| Feature | Adds | Crate |
| --- | --- | --- |
| `json` | `Value::Json` | `serde_json` |
| `uuid` | `Value::Uuid` | `uuid` |
| `jiff` | `Value::Date`, `Value::Time`, `Value::DateTime`, `Value::Timestamp` | `jiff` |
| `macros` | `#[derive(FromRow)]`, `#[derive(Table)]`, `migrations!`, and `seeds!`; the derive's `#[kiseri(json)]` field attribute also needs `json` | `kiseri-macros` |
| `tracing` | One event per executed query on the `kiseri::query` target (SQL, duration, rows, outcome); parameters only after `Kiseri::log_parameters(true)` | `tracing` |

## Drivers

Add one driver crate next to `kiseri`:

| Database | Crate |
| --- | --- |
| SQLite | [`kiseri-sqlite`](https://crates.io/crates/kiseri-sqlite) |
| Turso (embedded) | [`kiseri-turso`](https://crates.io/crates/kiseri-turso) |
| Turso Cloud (remote) | [`kiseri-libsql`](https://crates.io/crates/kiseri-libsql) |
| PostgreSQL | [`kiseri-postgres`](https://crates.io/crates/kiseri-postgres) |

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
