---
title: Examples
description: Runnable SQLite examples that go from a first query to joins, transactions, raw SQL, migrations, and streaming, each with its run command.
---

# Examples

:::warning Unreleased
The examples build against the repository. Nothing is released yet, and names can change before v0.1.0. See [Installation](/guide/installation#try-the-library).
:::

The repository ships thirteen runnable SQLite examples in [`examples/`](https://github.com/riipandi/kiseri/tree/main/examples), one crate per folder. Each one opens an in-memory database, builds its own tables, and prints what it does, so you can read the code and the output side by side. They go from basic to advanced; the order is a suggestion.

Clone the repository and run an example from anywhere inside it, with the package name `example-<folder>`:

```sh
cargo run -p example-sqlite-basic
```

| Example | What it shows | Guide |
| --- | --- | --- |
| [`sqlite-basic`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-basic/src/main.rs) | Open a database, create a table with the schema builder, insert rows, select them, and read values from a `Row` | [Running queries](/guide/running-queries) |
| [`sqlite-filtering-and-sorting`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-filtering-and-sorting/src/main.rs) | `and_where` (comparison, `in`, `like`, `is null`, `or` groups), `order_by`, `limit` and `offset`, `execute_take_first` and `execute_take_first_or_throw` | [Query builder](/guide/query-builder) |
| [`sqlite-joins`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-joins/src/main.rs) | Table and column aliases, `inner_join`, `left_join`, `select_all_from`, `group_by` and `having` | [Query builder](/guide/query-builder) |
| [`sqlite-insert-update-delete`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-insert-update-delete/src/main.rs) | Multi-row inserts, `returning`, `update_table`, `delete_from`, and the counts `execute_result` reports | [Running queries](/guide/running-queries#write-results) |
| [`sqlite-from-row`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-from-row/src/main.rs) | `#[derive(FromRow)]` with `Option`, `rename`, `default`, `try_from`, and `flatten`, and the `_as` execute methods | [Running queries](/guide/running-queries#decode-rows-into-a-struct) |
| [`sqlite-transactions`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-transactions/src/main.rs) | A transaction closure that commits or rolls back, a transaction you end yourself, and a savepoint | [Transactions](/guide/transactions) |
| [`sqlite-raw-sql`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-raw-sql/src/main.rs) | `sql::raw`, `AssertSqlSafe`, bound values, and `sql::id`: which to use when | [Query builder](/guide/query-builder#raw-sql) |
| [`sqlite-schema-and-introspection`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-schema-and-introspection/src/main.rs) | `create_table`, `alter_table`, indexes, `drop_table`, and `introspection().get_tables()` | [Schema builders](/guide/schema) |
| [`sqlite-migrations`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-migrations/src/main.rs) | A `Migrator` over SQL files in `migrations/` and one inline migration: run, `status`, rollback | [Migrations](/guide/migrations) |
| [`sqlite-embedded-sql-migrations`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-embedded-sql-migrations/src/main.rs) | `kiseri::migrations!` compiles the SQL files of `migrations/` into the binary, so it needs no files at run time | [Migrations](/guide/migrations#embed-a-folder-with-migrations) |
| [`sqlite-embedded-rust-migrations`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-embedded-rust-migrations/src/main.rs) | `kiseri::migrations!` over Rust migrations (`up` and `down` with the schema and query builders) and a SQL file in one folder | [Migrations](/guide/migrations#rust-migrations) |
| [`sqlite-streaming`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-streaming/src/main.rs) | `stream` and `stream_as` read in chunks, and stopping early | [Running queries](/guide/running-queries#streams) |
| [`sqlite-value-types`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-value-types/src/main.rs) | JSON, UUID, and date and time values, as stored and as read back | [Drivers](/guide/drivers#how-sqlite-stores-values) |

One more example, [`cli-migrate-runner`](https://github.com/riipandi/kiseri/blob/main/examples/cli-migrate-runner/src/main.rs), is not a database walkthrough: it is the `migrate` binary of the kind [Rust migrations through a runner](/guide/cli#rust-migrations) describe, and the CLI tests use it as their runner.

There are no Postgres examples yet. The query builder, transactions, schema builders, and migrations read the same on Postgres, with `PostgresDriver` in place of `SqliteDriver`: see [Drivers](/guide/drivers#postgres).
