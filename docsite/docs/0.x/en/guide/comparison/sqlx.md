---
title: Kiseri and SQLx
description: How Kiseri compares with SQLx, a toolkit for handwritten SQL checked at compile time, and which fits which job.
---

# Kiseri and SQLx

SQLx is a released toolkit for handwritten SQL, optionally checked by macros, and it includes its own drivers and pool. This page sets it next to Kiseri, row by row, and says where each is the better choice. The [overview](/guide/comparison/) covers the other options.

Kiseri's column describes v0.7.0, checked against the repository on 2026-12-18. A cell marked "Planned" does not exist yet; every other Kiseri cell exists in v0.7.0.

Checked against SQLx 0.9.1 on 2026-12-12. Each cell comes from the project's README, its rustdoc on docs.rs, or its source at that release (see [Sources](#sources)). Anything not confirmed there is left out, not guessed. Versions move, so check the project's own docs before you decide.

## Writing queries

| | Kiseri 0.7.0 | SQLx |
| --- | --- | --- |
| Approach | Query builder that makes a tree, compiled per dialect and run by a driver. It should feel familiar if you know Kysely | Handwritten SQL, optionally checked by macros. Its `QueryBuilder` appends text and binds values |
| How a query is written | Method chains with string table and column names | SQL strings, values bound with `bind` |
| Compile-time checking | Optional: `#[derive(Table)]` handles check a filter's value type and the two sides of a join. The string builder is unchecked, and no result type is inferred from the columns you select | `query!` macros check SQL against a development database or an offline cache |
| Runtime dialect choice | Yes: `Kiseri::new` takes the dialect, so one chain compiles for SQLite or Postgres. The dialect holds the driver that runs it | The `Any` driver picks the database from the URL scheme. Otherwise each database has its own types |
| Raw SQL | `sql::raw` takes a string literal. Dynamic text needs an explicit `AssertSqlSafe` | `&'static str` only. Dynamic text needs `AssertSqlSafe` |
| The query as data | An operation-node tree that can be inspected and rewritten, and is kept on the compiled query. [Plugins](/guide/plugins) rewrite it before it compiles | No tree: `QueryBuilder` holds a `String` and its arguments |

## Running queries

| | Kiseri 0.7.0 | SQLx |
| --- | --- | --- |
| Databases | SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, and SQL Server run today, more on the [roadmap](/guide/roadmap#database-support) | PostgreSQL, MySQL, MariaDB, SQLite |
| Async and runtime | Async. The core needs no runtime. The SQLite, Turso, and DuckDB drivers run on a thread of their own and need none; the Postgres driver takes a `Runtime` you choose: tokio (default), smol, or your own; the libSQL, MySQL, MariaDB, and SQL Server drivers run on tokio only | Async. tokio or async-std, chosen by a feature |
| Drivers | Included as separate crates, each with its dialect and its driver: `kiseri-sqlite` on `rusqlite`, `kiseri-postgres` on `tokio-postgres` with a pool of its own, `kiseri-turso` on `turso`, `kiseri-libsql` on `libsql`, `kiseri-mysql` on `mysql_async` (MySQL and MariaDB), `kiseri-mssql` on `tiberius`, and `kiseri-duckdb` on `duckdb`, more on the [roadmap](/guide/roadmap#database-support). The SQLite, Postgres, MySQL, SQL Server, and DuckDB crates keep the driver behind a default `driver` feature | Included. Its own Postgres and MySQL drivers in Rust, SQLite through `libsqlite3`. A pool is included |
| Typed results | `row.get::<T>` per column, and `#[derive(FromRow)]` with `execute_as` and `stream_as` | `FromRow` derive, `query_as`, or anonymous records from `query!` |

## Migrations and tooling

| | Kiseri 0.7.0 | SQLx |
| --- | --- | --- |
| Migrations | SQL files and Rust code. One file holds both directions. Each migration runs in its own transaction, with checksums | SQL files, embedded with `migrate!`. Reversible ones are `.up.sql` and `.down.sql` pairs |
| Rollback | The last batch, the last N, or back to a named migration | `sqlx migrate revert`, for reversible migrations |
| CLI | `kiseri`: migrations, seeds, database commands, and one-off queries. See [the `kiseri` command](/guide/cli) | `sqlx-cli`: `database create`, `migrate`, and `prepare` for the offline query cache |
| Maturity | v0.7.0. The tree, the dialects, the SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, and SQL Server drivers, the schema builders, the migrator, and the CLI are in it | 0.9.1, published 2026-11-18. Not yet 1.0 |

## When SQLx is the better choice

Pick SQLx when you want to write SQL yourself and have the compiler check it. `query!` asks a development database to validate each statement, so you get checked SQL and typed results without learning a query language, and any syntax your database accepts works. It includes its own drivers and pool. Kiseri is aimed at queries that are assembled at runtime, such as optional filters or one query shape compiled for two databases, where a SQL literal does not fit. It does not check SQL strings at compile time, and it leaves that job to SQLx.

## Sources

Checked on 2026-12-12:

- SQLx 0.9.1: [crates.io](https://crates.io/crates/sqlx), the [README](https://github.com/transact-rs/sqlx), the [`sqlx-cli` README](https://github.com/transact-rs/sqlx/blob/main/sqlx-cli/README.md), and the source of `QueryBuilder` and `SqlSafeStr` in `sqlx-core`. [Docs](https://docs.rs/sqlx/0.9.1/sqlx/).

The Kiseri column comes from the repository on 2026-12-18 and the project's own plans, which are listed on the [roadmap](/guide/roadmap) and can change before anything ships.
