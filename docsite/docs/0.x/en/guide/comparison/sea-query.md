---
title: Kiseri and SeaQuery
description: How Kiseri compares with SeaQuery, a query builder that builds SQL and leaves running it to you, and which fits which job.
---

# Kiseri and SeaQuery

SeaQuery is a released query builder that makes an AST and runs nothing, and it is the base of SeaORM. This page sets it next to Kiseri, row by row, and says where each is the better choice. The [overview](/guide/comparison/) covers the other options.

Kiseri's column describes v0.7.0, checked against the repository on 2026-12-18. A cell marked "Planned" does not exist yet; every other Kiseri cell exists in v0.7.0.

Checked against SeaQuery 1.0.2 on 2026-12-12. Each cell comes from the project's README, its rustdoc on docs.rs, or its source at that release (see [Sources](#sources)). Anything not confirmed there is left out, not guessed. Versions move, so check the project's own docs before you decide.

## Writing queries

| | Kiseri 0.7.0 | SeaQuery |
| --- | --- | --- |
| Approach | Query builder that makes a tree, compiled per dialect and run by a driver. It should feel familiar if you know Kysely | Query builder that makes an AST. The base of SeaORM |
| How a query is written | Method chains with string table and column names | Method chains with `Expr`, and strings or `Iden` types for names |
| Compile-time checking | Optional: `#[derive(Table)]` handles check a filter's value type and the two sides of a join. The string builder is unchecked, and no result type is inferred from the columns you select | Dynamic by design: statements are assembled at runtime |
| Runtime dialect choice | Yes: `Kiseri::new` takes the dialect, so one chain compiles for SQLite or Postgres. The dialect holds the driver that runs it | Statements are backend-neutral: pass a `PostgresQueryBuilder` or another backend to `build` |
| Filter method | `and_where`, and a second call joins with `and`. See [Why `and_where`](/guide/query-builder#why-and_where) | `and_where`, which also joins with `and` |
| Raw SQL | `sql::raw` takes a string literal. Dynamic text needs an explicit `AssertSqlSafe` | Custom expressions with `Expr::cust_with_values`, and a `raw_query!` macro with named parameters |
| The query as data | An operation-node tree that can be inspected and rewritten, and is kept on the compiled query. [Plugins](/guide/plugins) rewrite it before it compiles | An AST. The `audit` feature reports which tables a statement reads and writes |

## Running queries

| | Kiseri 0.7.0 | SeaQuery |
| --- | --- | --- |
| Databases | SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, and SQL Server run today, more on the [roadmap](/guide/roadmap#database-support) | MySQL, Postgres, SQLite. SQL Server under SeaORM X |
| Async and runtime | Async. The core needs no runtime. The SQLite, Turso, and DuckDB drivers run on a thread of their own and need none; the Postgres driver takes a `Runtime` you choose: tokio (default), smol, or your own; the libSQL, MySQL, MariaDB, and SQL Server drivers run on tokio only | None: it builds SQL and parameters and runs nothing |
| Drivers | Included as separate crates, each with its dialect and its driver: `kiseri-sqlite` on `rusqlite`, `kiseri-postgres` on `tokio-postgres` with a pool of its own, `kiseri-turso` on `turso`, `kiseri-libsql` on `libsql`, `kiseri-mysql` on `mysql_async` (MySQL and MariaDB), `kiseri-mssql` on `tiberius`, and `kiseri-duckdb` on `duckdb`, more on the [roadmap](/guide/roadmap#database-support). The SQLite, Postgres, MySQL, SQL Server, and DuckDB crates keep the driver behind a default `driver` feature | Bring your own. It integrates with SQLx, `postgres`, and `rusqlite` |
| Typed results | `row.get::<T>` per column, and `#[derive(FromRow)]` with `execute_as` and `stream_as` | Not in SeaQuery. SeaORM maps rows to entities |

## Migrations and tooling

| | Kiseri 0.7.0 | SeaQuery |
| --- | --- | --- |
| Migrations | SQL files and Rust code. One file holds both directions. Each migration runs in its own transaction, with checksums | Not in SeaQuery. SeaORM's `sea-orm-migration` writes migrations in Rust, with `up` and `down` |
| Rollback | The last batch, the last N, or back to a named migration | `migrate down`, or `-n` for the last N, from `sea-orm-cli` |
| CLI | `kiseri`: migrations, seeds, database commands, and one-off queries. See [the `kiseri` command](/guide/cli) | None in SeaQuery. `sea-orm-cli` runs migrations and generates entities |
| Maturity | v0.7.0. The tree, the dialects, the SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, and SQL Server drivers, the schema builders, the migrator, and the CLI are in it | 1.0.2, published 2026-08-12 |

## When SeaQuery is the better choice

Pick SeaQuery when you want a released, dynamic query builder today, or when you plan to use SeaORM, which is built on it. It builds statements as an AST for MySQL, Postgres, and SQLite, covers schema statements such as create and alter table, and leaves execution to the driver you already use. Kiseri takes the same tree-first view and differs in scope: it ships the executor, drivers, transactions, schema builders, and a migrator with the builder, a CLI, and plugins with it, with SQLite, Postgres, Turso, and libSQL as the databases it runs today.

## Sources

Checked on 2026-12-12:

- SeaQuery 1.0.2: [crates.io](https://crates.io/crates/sea-query), the [README](https://github.com/SeaQL/sea-query), and the [docs](https://docs.rs/sea-query/1.0.2/sea_query/). For migrations, [`sea-orm-migration`](https://crates.io/crates/sea-orm-migration) 2.0.4 and its [README](https://github.com/SeaQL/sea-orm/tree/master/sea-orm-migration).

The Kiseri column comes from the repository on 2026-12-18 and the project's own plans, which are listed on the [roadmap](/guide/roadmap) and can change before anything ships.
