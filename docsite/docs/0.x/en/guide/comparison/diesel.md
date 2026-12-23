---
title: Kiseri and Diesel
description: How Kiseri compares with Diesel, a schema-typed ORM and query builder, and which fits which job.
---

# Kiseri and Diesel

Diesel is a released ORM and query builder with a typed DSL over a generated schema, and it includes its own drivers, migrations, and CLI. This page sets it next to Kiseri, row by row, and says where each is the better choice. The [overview](/guide/comparison/) covers the other options.

Kiseri's column describes v0.8.0, checked against the repository on 2026-12-18. A cell marked "Planned" does not exist yet; every other Kiseri cell exists in v0.8.0.

Checked against Diesel 2.4.1 on 2026-12-12. Each cell comes from the project's README, its rustdoc on docs.rs, or its source at that release (see [Sources](#sources)). Anything not confirmed there is left out, not guessed. Versions move, so check the project's own docs before you decide.

## Writing queries

| | Kiseri 0.8.0 | Diesel |
| --- | --- | --- |
| Approach | Query builder that makes a tree, compiled per dialect and run by a driver. It should feel familiar if you know Kysely | ORM and query builder with a typed DSL |
| How a query is written | Method chains with string table and column names | `users::table.filter(...)` over a generated schema module |
| Compile-time checking | Optional: `#[derive(Table)]` handles check a filter's value type and the two sides of a join. The string builder is unchecked, and no result type is inferred from the columns you select | The compiler checks queries and result types against your schema |
| Runtime dialect choice | Yes: `Kiseri::new` takes the dialect, so one chain compiles for SQLite or Postgres. The dialect holds the driver that runs it | `#[derive(MultiConnection)]` makes an enum of connections to different databases. Otherwise the backend is a type |
| Raw SQL | `sql::raw` takes a string literal. Dynamic text needs an explicit `AssertSqlSafe` | `sql_query`, with values bound through `bind` |
| The query as data | An operation-node tree that can be inspected and rewritten, and is kept on the compiled query. [Plugins](/guide/plugins) rewrite it before it compiles | Extended through traits, including third-party backends |

## Running queries

| | Kiseri 0.8.0 | Diesel |
| --- | --- | --- |
| Databases | SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, and SQL Server run today, more on the [roadmap](/guide/roadmap#database-support) | PostgreSQL, MySQL, SQLite, MariaDB |
| Async and runtime | Async. The core needs no runtime. The SQLite, Turso, and DuckDB drivers run on a thread of their own and need none; the Postgres driver takes a `Runtime` you choose: tokio (default), smol, or your own; the libSQL, MySQL, MariaDB, and SQL Server drivers run on tokio only | `diesel` is synchronous. `diesel-async`, in the Diesel repository, adds async connections |
| Drivers | Included as separate crates, each with its dialect and its driver: `kiseri-sqlite` on `rusqlite`, `kiseri-postgres` on `tokio-postgres` with a pool of its own, `kiseri-turso` on `turso`, `kiseri-libsql` on `libsql`, `kiseri-mysql` on `mysql_async` (MySQL and MariaDB), `kiseri-mssql` on `tiberius`, and `kiseri-duckdb` on `duckdb`, more on the [roadmap](/guide/roadmap#database-support). The SQLite, Postgres, MySQL, SQL Server, and DuckDB crates keep the driver behind a default `driver` feature | Included. They wrap the C libraries `libpq`, `libmysqlclient`, and `libsqlite3`, which can be bundled |
| Typed results | `row.get::<T>` per column, and `#[derive(FromRow)]` with `execute_as` and `stream_as` | `Queryable`, `Selectable`, and `QueryableByName` derives |

## Migrations and tooling

| | Kiseri 0.8.0 | Diesel |
| --- | --- | --- |
| Migrations | SQL files and Rust code. One file holds both directions. Each migration runs in its own transaction, with checksums | `diesel_migrations`: a folder per migration with `up.sql` and `down.sql`, or Rust code. Each runs in its own transaction by default |
| Rollback | The last batch, the last N, or back to a named migration | `diesel migration revert` runs the most recent `down.sql`. `redo` reverts and reapplies it |
| CLI | `kiseri`: migrations, seeds, database commands, and one-off queries. See [the `kiseri` command](/guide/cli) | `diesel_cli`: `setup`, `migration`, `database`, and `print-schema` |
| Maturity | v0.8.0. The tree, the dialects, the SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, and SQL Server drivers, the schema builders, the migrator, and the CLI are in it | 2.4.1, published 2026-12-04 |

## When Diesel is the better choice

Pick Diesel when you want the compiler to check queries against your schema, together with a migration tool and a CLI that prints that schema. It is an ORM-style toolkit, and its typed DSL rejects a wrong column or type before the program runs. That precision costs a generated schema module and a type-heavy API. Kiseri starts from the opposite end: an untyped builder that is complete on its own, with an optional typed layer, written from your database by `kiseri schema:generate`, that checks a filter's value type and builds the same queries.

## Sources

Checked on 2026-12-12:

- Diesel 2.4.1: [crates.io](https://crates.io/crates/diesel), the [README](https://github.com/diesel-rs/diesel), the [docs](https://docs.rs/diesel/2.4.1/diesel/) (including [`MultiConnection`](https://docs.rs/diesel/2.4.1/diesel/derive.MultiConnection.html)), [`diesel_migrations` 2.4.0](https://docs.rs/diesel_migrations/2.4.0/diesel_migrations/), and the [`diesel_cli` README](https://github.com/diesel-rs/diesel/blob/main/diesel_cli/README.md).

The Kiseri column comes from the repository on 2026-12-18 and the project's own plans, which are listed on the [roadmap](/guide/roadmap) and can change before anything ships.
