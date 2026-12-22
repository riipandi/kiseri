---
title: Introduction
description: What Kiseri is, who it is for, and where the project stands.
---

# Introduction

Kiseri is a SQL query builder for Rust. You build a query with method chains, Kiseri turns it into a tree, and a dialect compiles that tree to SQL with bound parameters. There is no ORM and there are no hidden queries: the SQL you get is the SQL you asked for.

Kiseri is runtime-agnostic and database-agnostic, with two caveats that are true today. `kiseri`, its core, and `kiseri-sqlite` need no async runtime, and the Postgres driver runs on the one you pick: tokio or smol, or any other that implements its `Runtime` trait. Kiseri's own code is Rust and every Kiseri crate forbids `unsafe`, but `kiseri-sqlite` links the C SQLite library through `rusqlite` (its `bundled` feature), and dependencies may use `unsafe` themselves.

:::note Status
Kiseri v0.7.0 has the query builder, the SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, and SQL Server dialects, and drivers that run queries on all of them: queries run in transactions, stream their rows, decode into your structs, and cancel when their future is dropped. Schema builders, schema introspection, and migrations run on all eight databases too, and the `kiseri` command runs migrations, seeds, and one-off queries from a terminal. Below 1.0, a release that changes the API raises the minor number. Pages and features that are not built are marked **Planned**.
:::

## Who it is for

- Rust developers who want to write SQL-shaped queries without string concatenation and without an ORM.
- Teams that already know [Kysely](https://github.com/kysely-org/kysely): the builder should feel familiar to them, in a Rust service.
- Projects that run on more than one database (SQLite or Postgres today, with more on the [roadmap](/guide/roadmap#database-support)) and need one query to compile for each.

## Principles

- **Familiar names.** Builder methods keep the names you know from SQL and from Kysely, in snake_case: `select_from`, `inner_join`, `on_conflict`. A deliberate difference has a reason, and the reason is written down.
- **SQL stays visible.** Every query can be compiled and inspected without a database. There are no implicit queries, lazy loading, or identity maps.
- **Safe by construction.** Values are always bound as parameters and identifiers are always quoted. Raw SQL is available, and its name says so.
- **Dialects are plugins, not forks.** One query tree compiles to every dialect: SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, and SQL Server. Adding a driver never means copying the compiler.
- **Untyped works, typed is opt-in.** The dynamic builder is complete on its own. The typed layer, `#[derive(Table)]` structs that you write or generate from the schema, checks a filter's value type and builds the same queries. See [Typed queries](/guide/typed-queries).

## What it will not do

- It is not an ORM: no relations, change tracking, or model lifecycles.
- It does not check handwritten SQL strings at compile time.
- It does not support databases beyond SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, and SQL Server yet. The [roadmap](/guide/roadmap#database-support) sets the release each next one targets.

## Acknowledgements

Kiseri builds on ideas from these open-source projects:

- **[Kysely](https://github.com/kysely-org/kysely)** by Sami Koskimäki and contributors (MIT): the design reference, from the query tree compiled per dialect and the builder method names to plugins, the migrator, and introspection.
- **[SQLx](https://github.com/transact-rs/sqlx)** (MIT or Apache-2.0): the attributes of `#[derive(FromRow)]`, `AssertSqlSafe` for raw SQL, and migrations embedded at compile time.
- **[SeaQuery](https://github.com/SeaQL/sea-query)** (MIT or Apache-2.0): `and_where` as the filter method, since `where` is a Rust keyword.
- **[Laravel for Rust](https://github.com/laravel/rust-framework)** (MIT): namespaced CLI commands such as `migration:run`, migration batches that roll back together, and a per-migration transaction switch.

## Next

- [Comparison](/guide/comparison/) sets Kiseri next to hand-written SQL, SQLx, SeaQuery, and Diesel.
- [Installation](/guide/installation) lists the CLI install channels, the crates, and how to add Kiseri to a project.
- [The `kiseri` command](/guide/cli) is the reference for every command and flag.
- [Query builder](/guide/query-builder) shows how a query compiles, with the SQL it produces.
- [Running queries](/guide/running-queries) runs a query and reads its rows. [Transactions](/guide/transactions), [drivers](/guide/drivers), [errors](/guide/operations/errors), [cancellation](/guide/operations/cancellation), and [logging](/guide/operations/logging) follow.
- [Limitations](/guide/limitations) lists what Kiseri does not do yet.
- [Roadmap](/guide/roadmap) lists what comes first.
