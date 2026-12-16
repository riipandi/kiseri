---
title: Database drivers
description: What a Kiseri driver does, which databases have one, and how to use a dialect without its driver.
---

# Database drivers

A driver runs the SQL that a dialect compiles. It opens the connection to the database, sends each query with its bound parameters, and turns the reply into rows and counts. The core crate, `kiseri`, defines the two traits a driver implements and knows no database by name; each database has one crate that holds both its dialect and its driver.

You build a driver, give it to the dialect (`SqliteDialect::new(driver)` or `PostgresDialect::new(driver)`), and give the dialect to `Kiseri::new`. For SQLite, `use kiseri_sqlite::{SqliteDialect, SqliteDriver};` is all the imports you need.

| Database | Crate | Built on | Status |
| --- | --- | --- | --- |
| SQLite | `kiseri-sqlite` | `rusqlite`, with bundled SQLite | Works |
| Postgres | `kiseri-postgres` | `tokio-postgres`, on tokio or smol or a runtime of yours | Works |
| Turso (embedded) | `kiseri-turso` | `turso` | Planned for v0.2.0: no API yet |
| Turso Cloud (remote) | `kiseri-libsql` | `libsql` | Planned for v0.2.0: no API yet |

:::warning Unreleased
Both drivers work in the repository. Nothing is released yet, and names can change before v0.1.0. See [Installation](/guide/installation#try-the-library).
:::

## In this section

| Page | Read it when |
| --- | --- |
| [Official drivers](/guide/drivers/official) | You want to pick a driver, or compare the ones that ship with Kiseri |
| [SQLite](/guide/drivers/official/sqlite) | You open a file or an in-memory database, and want to know how values are stored |
| [Postgres](/guide/drivers/official/postgres) | You connect to a server, choose a runtime and pool settings, or turn on TLS |
| [Turso](/guide/drivers/official/turso) and [libSQL](/guide/drivers/official/libsql) | You wonder when those two arrive |
| [Building your driver](/guide/drivers/building) | You write a driver and a dialect for a database that has none |

## Compile-only use without the driver

The driver is the default Cargo feature `driver` of `kiseri-sqlite` and `kiseri-postgres`. With `default-features = false` a crate is the dialect alone: it compiles SQL through `SqliteDialect::compile_only()` or `PostgresDialect::compile_only()` and builds neither `rusqlite` (a C library) nor `tokio-postgres` and its pool. Use it when you only need the SQL text, or when you write a driver of your own for the same database.

```toml
[dependencies]
kiseri = { path = "../kiseri/crates/kiseri" }
kiseri-postgres = { path = "../kiseri/crates/kiseri-postgres", default-features = false }
```

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());
let query = db.select_from("wizard").select_all().and_where("house_id", "=", 1).compile()?;
assert_eq!(query.sql, r#"select * from "wizard" where "house_id" = $1"#);
```

The `json`, `uuid`, and `jiff` features work with or without `driver`.

A driver of your own for the same database starts from the same dialect-only crate: see [Building your driver](/guide/drivers/building).
