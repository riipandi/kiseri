# Kiseri

A runtime-agnostic, database-agnostic SQL query builder for Rust. You build queries with method chains, Kiseri turns them into a tree, and a dialect compiles that tree to SQL with bound parameters.

> **Status:** v0.1.0, the first release, in early and active development. It is usable, and its tests run against real SQLite and Postgres databases, but it has not been proven in production yet.

## Install

This crate knows no database. Add it with the driver crate of yours:

```sh
cargo add kiseri kiseri-sqlite     # SQLite
cargo add kiseri kiseri-postgres   # PostgreSQL
```

| Database | Crate |
| --- | --- |
| SQLite | [`kiseri-sqlite`](https://crates.io/crates/kiseri-sqlite) |
| PostgreSQL | [`kiseri-postgres`](https://crates.io/crates/kiseri-postgres) |

Each driver crate's README has a first query.

## What it holds

- The query builders (`select_from`, `insert_into`, `replace_into`, `update_table`, `delete_from`, `merge_into`, and `with` for common table expressions), the expression builder, and the `sql` helpers for raw SQL.
- The execute methods (`execute`, `execute_take_first`, `execute_as`, `execute_result`, `stream`, `stream_as`), `Row` and `FromRow`, transactions with savepoints, and query cancellation. A raw `sql` expression runs as a statement of its own through `Expression::execute`.
- The `Dialect` traits and the default query compiler. Each database's dialect, compiler, adapter, and introspector live in its driver crate: `Kiseri::new(SqliteDialect::new(driver))` runs queries, while `SqliteDialect::compile_only()` and `PostgresDialect::compile_only()` only compile them.
- The traits a database driver implements (`Driver`, `DatabaseConnection`).
- The schema builders (`create_table`, `alter_table`, `drop_table`, `create_index`, `drop_index`) and schema introspection (`db.introspection().get_tables()`).
- The `Migrator`, which runs SQL and Rust migrations in batches, with checksums, a transaction per migration, and a lock on Postgres.
- Plugins (`WithSchema`, `CamelCase`, `ParseJsonResults`, `DeduplicateJoins`) that rewrite a query before it compiles and its rows after it runs.

## Features

None is on by default.

| Feature | Adds | Crate |
| --- | --- | --- |
| `json` | `Value::Json` | `serde_json` |
| `uuid` | `Value::Uuid` | `uuid` |
| `jiff` | `Value::Date`, `Value::Time`, `Value::DateTime`, `Value::Timestamp` | `jiff` |
| `macros` | `#[derive(FromRow)]`, `#[derive(Table)]`, `migrations!`, and `seeds!`; the derive's `#[kiseri(json)]` field attribute also needs `json` | `kiseri-macros` |
| `tracing` | One event per executed query on the `kiseri::query` target (SQL, duration, rows, outcome); parameters only after `Kiseri::log_parameters(true)` | `tracing` |

`json`, `uuid`, and `jiff` each come with `From` and `FromValue` conversions for their `Value` variants.

## Documentation

- [Guide](https://riipandi.github.io/kiseri/guide/introduction): the query builder, transactions, migrations, and the CLI.
- [API reference](https://docs.rs/kiseri), built with every feature.
- [Limitations](https://riipandi.github.io/kiseri/guide/limitations): what Kiseri does not do yet.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
