---
title: Database drivers
description: What a Kiseri driver does, which databases have one, and how to use a dialect without its driver.
---

# Database drivers

A driver runs the SQL that a dialect compiles. It opens the connection to the database, sends each query with its bound parameters, and turns the reply into rows and counts. The core crate, `kiseri`, defines the two traits a driver implements and knows no database by name; each database has one crate that holds both its dialect and its driver.

You build a driver, give it to the dialect (`SqliteDialect::new(driver)`, `PostgresDialect::new(driver)`, `MysqlDialect::new(driver)`, `MssqlDialect::new(driver)`, `DuckdbDialect::new(driver)`, `ClickhouseDialect::new(driver)`, or `LibsqlDialect::new(driver)`), and give the dialect to `Kiseri::new`. For SQLite, `use kiseri_sqlite::{SqliteDialect, SqliteDriver};` is all the imports you need.

| Database | Crate | Built on | Status |
| --- | --- | --- | --- |
| SQLite | `kiseri-sqlite` | `rusqlite`, with bundled SQLite | Works |
| Postgres | `kiseri-postgres` | `tokio-postgres`, on tokio or smol or a runtime of yours | Works |
| Turso (embedded) | `kiseri-turso` | `turso`, a Rust rewrite of SQLite | Works |
| libSQL (remote) | `kiseri-libsql` | `libsql`, over HTTP, on tokio | Works |
| MySQL | `kiseri-mysql` | `mysql_async`, on tokio | Works |
| MariaDB | `kiseri-mysql` | `mysql_async`, on tokio, shared with MySQL | Works |
| DuckDB | `kiseri-duckdb` | `duckdb`, with a bundled DuckDB, on a thread of its own | Works |
| SQL Server | `kiseri-mssql` | `tiberius`, on tokio | Works |
| ClickHouse | `kiseri-clickhouse` | `clickhouse`, over HTTP, on tokio | Works |

## In this section

| Page | Read it when |
| --- | --- |
| [Official drivers](/guide/drivers/official) | You want to pick a driver, or compare the ones that ship with Kiseri |
| [SQLite](/guide/drivers/official/sqlite) | You open a file or an in-memory database, and want to know how values are stored |
| [Postgres](/guide/drivers/official/postgres) | You connect to a server, choose a runtime and pool settings, or turn on TLS |
| [Turso](/guide/drivers/official/turso) | You open an embedded Turso file, and want encryption, MVCC, or sync with Turso Cloud |
| [libSQL](/guide/drivers/official/libsql) | You connect to a `libsql-server` or Turso Cloud, and want the pool, timeouts, and TLS |
| [MySQL](/guide/drivers/official/mysql) | You connect to a MySQL server, and want the pool, TLS, the session settings, and what MySQL cannot run |
| [MariaDB](/guide/drivers/official/mariadb) | You connect to a MariaDB server, and want its `returning`, what it refuses, and how its errors differ |
| [DuckDB](/guide/drivers/official/duckdb) | You open a DuckDB file or an in-memory database, and want the sequence key, the one connection, and what DuckDB cannot run |
| [SQL Server](/guide/drivers/official/mssql) | You connect to SQL Server, and want the pool, TLS, `output`, pagination, and what T-SQL cannot run |
| [ClickHouse](/guide/drivers/official/clickhouse) | You connect to ClickHouse, and want engines, large inserts, updates as mutations, the settings the driver sends, and what ClickHouse cannot run |
| [Building your driver](/guide/drivers/building) | You write a driver and a dialect for a database that has none |

## Compile-only use without the driver

The driver is the default Cargo feature `driver` of `kiseri-sqlite`, `kiseri-postgres`, `kiseri-mysql`, `kiseri-mssql`, `kiseri-duckdb`, and `kiseri-clickhouse`. With `default-features = false` a crate is the dialect alone: it compiles SQL through `SqliteDialect::compile_only()`, `PostgresDialect::compile_only()`, `MysqlDialect::compile_only()`, `MssqlDialect::compile_only()`, `DuckdbDialect::compile_only()`, or `ClickhouseDialect::compile_only()` and builds neither `rusqlite` (a C library), nor `tokio-postgres` and its pool, nor `mysql_async`, nor `tiberius` and its TLS (a C library), nor DuckDB (a C++ engine). Use it when you only need the SQL text, or when you write a driver of your own for the same database.

```toml
[dependencies]
kiseri = "0.8"
kiseri-postgres = { version = "0.8", default-features = false }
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
