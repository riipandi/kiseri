---
title: Comparison
description: How Kiseri compares with handwritten SQL on the driver, SQLx, SeaQuery, and Diesel, and which one fits which job.
---

# Comparison

Kiseri's column describes v0.8.0, checked against the repository on the date below. A cell marked "Planned" does not exist yet; every other Kiseri cell exists in v0.8.0. The projects here solve different problems: one checks handwritten SQL, one builds SQL as a tree, one gives you a schema-typed query language. The fourth option is no library at all: SQL written by hand and run on the database driver. These pages are here to help you pick, and they say where each one is the better choice.

Checked against SQLx 0.9.1, SeaQuery 1.0.2, and Diesel 2.4.1 on 2026-12-12, and against `rusqlite` 0.44.0 and `tokio-postgres` 0.7.19 on 2026-12-14. Each cell comes from the project's README, its rustdoc on docs.rs, or its source at that release. Anything not confirmed there is left out, not guessed. Versions move, so check the project's own docs before you decide.

## The options

| Page | Read it when |
| --- | --- |
| [Hand-written SQL](/guide/comparison/raw-sql) | You are weighing Kiseri against SQL strings on `rusqlite` or `tokio-postgres`, with no builder |
| [SQLx](/guide/comparison/sqlx) | You want to write SQL yourself and have the compiler check it |
| [SeaQuery](/guide/comparison/sea-query) | You want a released query builder that makes an AST, or you plan to use SeaORM |
| [Diesel](/guide/comparison/diesel) | You want the compiler to check queries against your schema |

## At a glance

Each page has the full comparison with sources. This table is the short version.

| | Kiseri 0.8.0 | Hand-written SQL | SQLx | SeaQuery | Diesel |
| --- | --- | --- | --- | --- | --- |
| Approach | Query builder that makes a tree, compiled per dialect and run by a driver | SQL strings, run on the driver crate | Handwritten SQL, optionally checked by macros | Query builder that makes an AST | ORM and query builder with a typed DSL |
| Compile-time checking | Optional: `#[derive(Table)]` handles check a filter's value type and the two sides of a join. The string builder is unchecked, and no result type is inferred from the columns you select | None: the SQL is a string to the Rust compiler | `query!` macros check SQL against a development database or an offline cache | Dynamic by design: statements are assembled at runtime | The compiler checks queries and result types against your schema |
| Databases | SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, and SQL Server run today, more on the [roadmap](/guide/roadmap#database-support) | One crate per database: `rusqlite` for SQLite, `tokio-postgres` for Postgres | PostgreSQL, MySQL, MariaDB, SQLite | MySQL, Postgres, SQLite. SQL Server under SeaORM X | PostgreSQL, MySQL, SQLite, MariaDB |
| Async | Async. The core needs no runtime. The SQLite, Turso, and DuckDB drivers run on a thread of their own and need none; the Postgres driver takes a `Runtime` you choose: tokio (default), smol, or your own; the libSQL, MySQL, MariaDB, and SQL Server drivers run on tokio only | `rusqlite` is synchronous; `tokio-postgres` is async | Async. tokio or async-std, chosen by a feature | None: it builds SQL and parameters and runs nothing | `diesel` is synchronous. `diesel-async` adds async connections |
| Drivers | Included as separate crates: `kiseri-sqlite` on `rusqlite`, `kiseri-postgres` on `tokio-postgres` with a pool of its own, `kiseri-turso` on `turso`, `kiseri-libsql` on `libsql`, `kiseri-mysql` on `mysql_async` (MySQL and MariaDB), `kiseri-mssql` on `tiberius`, and `kiseri-duckdb` on `duckdb` | The driver crate is the whole tool | Included. A pool is included | Bring your own | Included. They wrap the C libraries `libpq`, `libmysqlclient`, and `libsqlite3` |
| Migrations | SQL files and Rust code. One file holds both directions. Each migration runs in its own transaction, with checksums | Not in either driver crate | SQL files, embedded with `migrate!` | Not in SeaQuery. SeaORM's `sea-orm-migration` writes migrations in Rust | `diesel_migrations`: a folder per migration with `up.sql` and `down.sql`, or Rust code |
| Maturity | v0.8.0 | `rusqlite` 0.44.0, `tokio-postgres` 0.7.19 | 0.9.1, published 2026-11-18. Not yet 1.0 | 1.0.2, published 2026-08-12 | 2.4.1, published 2026-12-04 |

The Kiseri column comes from the repository on 2026-12-18 and the project's own plans, which are listed on the [roadmap](/guide/roadmap) and can change before anything ships.
