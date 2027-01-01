# Kiseri

Build SQL queries in Rust with method chains, and get SQL with bound parameters back. This is the core crate: the query builders, transactions, schema builders, and migrations. It names no database, so you add it together with the driver crate for yours.

> **Status:** v0.11.0, in early and active development. It is usable, and its tests run against real SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, SQL Server, and ClickHouse databases, but it has not been proven in production yet.

## Install

```sh
cargo add kiseri kiseri-sqlite     # SQLite
cargo add kiseri kiseri-postgres   # PostgreSQL
```

[`kiseri-mysql`](https://crates.io/crates/kiseri-mysql) (MySQL), [`kiseri-turso`](https://crates.io/crates/kiseri-turso) (embedded Turso), and [`kiseri-libsql`](https://crates.io/crates/kiseri-libsql) (remote libSQL) work the same way. Each driver crate's README has its own first query.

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

## What you can rely on

- Queries read like SQL, and every value is bound as a parameter. See the [query builder](https://riipandi.github.io/kiseri/guide/query-builder).
- Rows come back as values or as your own structs, and large results can be streamed. See [running queries](https://riipandi.github.io/kiseri/guide/running-queries).
- Transactions and savepoints work on every driver, and dropping a query cancels it. See [transactions](https://riipandi.github.io/kiseri/guide/transactions).
- Plugins can rewrite every query before it runs and every row after, for example to map camelCase names or to add a schema. See [plugins](https://riipandi.github.io/kiseri/guide/plugins).
- Tables and migrations, in SQL or Rust, are built in. See [schema builders](https://riipandi.github.io/kiseri/guide/schema) and [migrations](https://riipandi.github.io/kiseri/guide/migrations).

## Features

None is on by default.

- `json`, `uuid`, `jiff`: store JSON, UUID, and date and time values.
- `macros`: derive macros for rows and tables, and migrations embedded in your binary.
- `tracing`: one log event for every query that runs.

## Learn more

- The [Kiseri docs](https://riipandi.github.io/kiseri/) start with the [introduction](https://riipandi.github.io/kiseri/guide/introduction).
- [API reference](https://docs.rs/kiseri) on docs.rs.
- [Examples](https://riipandi.github.io/kiseri/guide/examples): sixteen small programs you can run from a checkout.
- [Limitations](https://riipandi.github.io/kiseri/guide/limitations): what Kiseri does not do yet.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
