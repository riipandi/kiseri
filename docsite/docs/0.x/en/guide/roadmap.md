---
title: Roadmap
description: The order Kiseri is built in, which steps have landed in the repository, and what is planned next.
---

# Roadmap

The order is the order of work, and each step builds on the one before it. Steps 1 to 6 have landed in the repository and are not released yet (the first release is v0.1.0).

1. **The query tree and the SQL compilers.** Done, unreleased. The tree that every builder produces, and the compilers for SQLite and Postgres (each in its driver crate), tested against a reference set of expected SQL for each dialect. See the [query builder](/guide/query-builder).
2. **Running queries.** Done, unreleased. Drivers for SQLite and Postgres, rows and `#[derive(FromRow)]`, transactions with savepoints, streams, and query cancellation. See [running queries](/guide/running-queries), [transactions](/guide/transactions), [drivers](/guide/drivers), [errors](/guide/operations/errors), and [cancellation](/guide/operations/cancellation). The Turso and libSQL drivers come after SQLite and Postgres are complete.
3. **Schema builders and migrations.** Done, unreleased. Create, alter, and drop tables and indexes from Rust, read a database's tables and columns, and run migrations from SQL files or from Rust code, in batches with checksums and a lock on Postgres. See [schema builders](/guide/schema) and [migrations](/guide/migrations).
4. **The `kiseri` command.** Done, unreleased. Migrations, seeds, databases, and one-off queries from the terminal, configured by `kiseri.toml` and the environment, with Rust migrations and Rust seeds run through your own binary. See [the `kiseri` command](/guide/cli). Not in it: TLS to Postgres and Turso and libSQL.
5. **A wider query surface.** Done, unreleased. Joins with several conditions and lateral joins, functions, aggregates, window functions and `case`, set operations, common table expressions, `on_conflict`, JSON paths and helpers, `merge_into` on Postgres, and [plugins](/guide/plugins) (`WithSchema`, `CamelCase`, `ParseJsonResults`, `DeduplicateJoins`). See the [query builder](/guide/query-builder) and [limitations](/guide/limitations).
6. **An optional typed layer.** Done, unreleased. `#[derive(Table)]` gives table and column handles that check a filter's value type and a join, `New` and `Patch` structs for inserts and updates, and `kiseri schema:generate` writes the structs from your database. The untyped builder stays complete on its own. See [typed queries](/guide/typed-queries) and [schema commands](/guide/cli/schema).

## Database support

v0.1.0 ships SQLite and Postgres. More databases follow, one release at a time:

| Release | Databases |
| --- | --- |
| v0.2.0 | Turso, libSQL |
| v0.3.0 | MySQL, MariaDB |
| v0.4.0 | DuckDB |
| v0.5.0 | MSSQL |
| v0.6.0 | ClickHouse |
| v0.7.0 | Neon |

These are targets, not promises: each driver is researched before it is built, and what the research finds can move it.

Follow progress in the [repository](https://github.com/riipandi/kiseri) and the [release notes](/releases).
