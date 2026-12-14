---
title: Comparison
description: How kiseri compares with SQLx, SeaQuery, and Diesel, and which one fits which job.
---

# Comparison

Kiseri is unreleased, so its column describes the repository on the date below, not a published release. A cell marked "Planned" does not exist yet; every other kiseri cell exists in the repository today. The other three projects are released and solve different problems: one checks handwritten SQL, one builds SQL as a tree, one gives you a schema-typed query language. This page is here to help you pick, and it says where each one is the better choice.

Checked against SQLx 0.9.1, SeaQuery 1.0.2, and Diesel 2.4.1 on 2026-12-12. Each cell comes from the project's README, its rustdoc on docs.rs, or its source at that release (see [Sources](#sources)). Anything not confirmed there is left out, not guessed. Versions move, so check the project's own docs before you decide.

## Writing queries

| | Kiseri (unreleased) | SQLx | SeaQuery | Diesel |
| --- | --- | --- | --- | --- |
| Approach | Query builder that makes a tree, compiled per dialect and run by a driver. It should feel familiar if you know Kysely | Handwritten SQL, optionally checked by macros. Its `QueryBuilder` appends text and binds values | Query builder that makes an AST. The base of SeaORM | ORM and query builder with a typed DSL |
| How a query is written | Method chains with string table and column names | SQL strings, values bound with `bind` | Method chains with `Expr`, and strings or `Iden` types for names | `users::table.filter(...)` over a generated schema module |
| Compile-time checking | None in the untyped builder. An optional typed layer is planned | `query!` macros check SQL against a development database or an offline cache | Dynamic by design: statements are assembled at runtime | The compiler checks queries and result types against your schema |
| Runtime dialect choice | Yes: `Kiseri::new` takes the dialect, so one chain compiles for SQLite or Postgres. The dialect holds the driver that runs it | The `Any` driver picks the database from the URL scheme. Otherwise each database has its own types | Statements are backend-neutral: pass a `PostgresQueryBuilder` or another backend to `build` | `#[derive(MultiConnection)]` makes an enum of connections to different databases. Otherwise the backend is a type |
| Raw SQL | `sql::raw` takes a string literal. Dynamic text needs an explicit `AssertSqlSafe` | `&'static str` only. Dynamic text needs `AssertSqlSafe` | Custom expressions with `Expr::cust_with_values`, and a `raw_query!` macro with named parameters | `sql_query`, with values bound through `bind` |
| The query as data | An operation-node tree that can be inspected and rewritten, and is kept on the compiled query. Plugins that rewrite it before it compiles are planned | No tree: `QueryBuilder` holds a `String` and its arguments | An AST. The `audit` feature reports which tables a statement reads and writes | Extended through traits, including third-party backends |

## Running queries

| | Kiseri (unreleased) | SQLx | SeaQuery | Diesel |
| --- | --- | --- | --- | --- |
| Databases | SQLite and Postgres run today. Turso and libSQL are planned | PostgreSQL, MySQL, MariaDB, SQLite | MySQL, Postgres, SQLite. SQL Server under SeaORM X | PostgreSQL, MySQL, SQLite, MariaDB |
| Async and runtime | Async. The core needs no runtime. The SQLite driver runs on a thread of its own and needs none; the Postgres driver needs tokio | Async. tokio or async-std, chosen by a feature | None: it builds SQL and parameters and runs nothing | `diesel` is synchronous. `diesel-async`, in the Diesel repository, adds async connections |
| Drivers | Included as separate crates, each with its dialect and a driver behind a default `driver` feature: `kiseri-sqlite` on `rusqlite`, and `kiseri-postgres` on `tokio-postgres` with a `deadpool-postgres` pool. Turso and libSQL drivers are planned | Included. Its own Postgres and MySQL drivers in Rust, SQLite through `libsqlite3`. A pool is included | Bring your own. It integrates with SQLx, `postgres`, and `rusqlite` | Included. They wrap the C libraries `libpq`, `libmysqlclient`, and `libsqlite3`, which can be bundled |
| Typed results | `row.get::<T>` per column, and `#[derive(FromRow)]` with `execute_as` and `stream_as` | `FromRow` derive, `query_as`, or anonymous records from `query!` | Not in SeaQuery. SeaORM maps rows to entities | `Queryable`, `Selectable`, and `QueryableByName` derives |

## Migrations and tooling

| | Kiseri (unreleased) | SQLx | SeaQuery | Diesel |
| --- | --- | --- | --- | --- |
| Migrations | SQL files and Rust code. One file holds both directions. Each migration runs in its own transaction, with checksums | SQL files, embedded with `migrate!`. Reversible ones are `.up.sql` and `.down.sql` pairs | Not in SeaQuery. SeaORM's `sea-orm-migration` writes migrations in Rust, with `up` and `down` | `diesel_migrations`: a folder per migration with `up.sql` and `down.sql`, or Rust code. Each runs in its own transaction by default |
| Rollback | The last batch, the last N, or back to a named migration | `sqlx migrate revert`, for reversible migrations | `migrate down`, or `-n` for the last N, from `sea-orm-cli` | `diesel migration revert` runs the most recent `down.sql`. `redo` reverts and reapplies it |
| CLI | `kiseri`: migrations, seeds, database commands, and one-off queries. See [the kiseri command](/guide/cli) | `sqlx-cli`: `database create`, `migrate`, and `prepare` for the offline query cache | None in SeaQuery. `sea-orm-cli` runs migrations and generates entities | `diesel_cli`: `setup`, `migration`, `database`, and `print-schema` |
| Maturity | Unreleased. The tree, the dialects, the SQLite and Postgres drivers, the schema builders, the migrator, and the CLI are in the repository | 0.9.1, published 2026-11-18. Not yet 1.0 | 1.0.2, published 2026-08-12 | 2.4.1, published 2026-12-04 |

## When each is the better choice

### SQLx

Pick SQLx when you want to write SQL yourself and have the compiler check it. `query!` asks a development database to validate each statement, so you get checked SQL and typed results without learning a query language, and any syntax your database accepts works. It includes its own drivers and pool, and it covers MySQL and MariaDB, which kiseri does not. Kiseri is aimed at queries that are assembled at runtime, such as optional filters or one query shape compiled for two databases, where a SQL literal does not fit. It does not check SQL strings at compile time, and it leaves that job to SQLx.

### SeaQuery

Pick SeaQuery when you want a released, dynamic query builder today, or when you plan to use SeaORM, which is built on it. It builds statements as an AST for MySQL, Postgres, and SQLite, covers schema statements such as create and alter table, and leaves execution to the driver you already use. Kiseri takes the same tree-first view and differs in scope: it ships the executor, drivers, transactions, schema builders, and a migrator with the builder, and a CLI with it, and plans plugins to follow, with SQLite and Postgres as the first two databases.

### Diesel

Pick Diesel when you want the compiler to check queries against your schema, together with a migration tool and a CLI that prints that schema. It is an ORM-style toolkit, and its typed DSL rejects a wrong column or type before the program runs. That precision costs a generated schema module and a type-heavy API. Kiseri starts from the opposite end: an untyped builder that is complete on its own, with a typed layer generated from the schema planned for later and building the same queries.

## Sources

Checked on 2026-12-12:

- SQLx 0.9.1: [crates.io](https://crates.io/crates/sqlx), the [README](https://github.com/transact-rs/sqlx), the [`sqlx-cli` README](https://github.com/transact-rs/sqlx/blob/main/sqlx-cli/README.md), and the source of `QueryBuilder` and `SqlSafeStr` in `sqlx-core`. [Docs](https://docs.rs/sqlx/0.9.1/sqlx/).
- SeaQuery 1.0.2: [crates.io](https://crates.io/crates/sea-query), the [README](https://github.com/SeaQL/sea-query), and the [docs](https://docs.rs/sea-query/1.0.2/sea_query/). For migrations, [`sea-orm-migration`](https://crates.io/crates/sea-orm-migration) 2.0.4 and its [README](https://github.com/SeaQL/sea-orm/tree/master/sea-orm-migration).
- Diesel 2.4.1: [crates.io](https://crates.io/crates/diesel), the [README](https://github.com/diesel-rs/diesel), the [docs](https://docs.rs/diesel/2.4.1/diesel/) (including [`MultiConnection`](https://docs.rs/diesel/2.4.1/diesel/derive.MultiConnection.html)), [`diesel_migrations` 2.4.0](https://docs.rs/diesel_migrations/2.4.0/diesel_migrations/), and the [`diesel_cli` README](https://github.com/diesel-rs/diesel/blob/main/diesel_cli/README.md).

The kiseri column comes from the repository on 2026-12-13 and the project's own plans, which are listed on the [roadmap](/guide/roadmap) and can change before anything ships.
