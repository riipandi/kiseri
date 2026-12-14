---
title: Examples
description: Runnable SQLite examples that go from a first query to joins, transactions, raw SQL, migrations, and streaming, each with its run command.
---

# Examples

:::warning Unreleased
The examples build against the repository. Nothing is released yet, and names can change before v0.1.0. See [Installation](/guide/installation#try-the-library).
:::

The `kiseri-sqlite` crate ships eleven runnable examples in [`crates/kiseri-sqlite/examples/`](https://github.com/riipandi/kiseri/tree/main/crates/kiseri-sqlite/examples). Each one opens an in-memory database, builds its own tables, and prints what it does, so you can read the code and the output side by side. They go from basic to advanced; the order is a suggestion.

Clone the repository and run an example from its root:

```sh
cargo run -p kiseri-sqlite --example 01_basic
```

| Example | What it shows | Guide |
| --- | --- | --- |
| [`01_basic`](https://github.com/riipandi/kiseri/blob/main/crates/kiseri-sqlite/examples/01_basic.rs) | Open a database, create a table, insert rows, select them, read values from a `Row` | [Running queries](/guide/running-queries) |
| [`02_filtering_and_sorting`](https://github.com/riipandi/kiseri/blob/main/crates/kiseri-sqlite/examples/02_filtering_and_sorting.rs) | `where_`, `order_by`, `limit` and `offset`, `execute_take_first` and `execute_take_first_or_throw` | [Query builder](/guide/query-builder) |
| [`03_joins`](https://github.com/riipandi/kiseri/blob/main/crates/kiseri-sqlite/examples/03_joins.rs) | Aliases, inner and left joins, `group_by` and `having` | [Query builder](/guide/query-builder) |
| [`04_insert_update_delete`](https://github.com/riipandi/kiseri/blob/main/crates/kiseri-sqlite/examples/04_insert_update_delete.rs) | Multi-row inserts, `returning`, updates, deletes, affected rows | [Running queries](/guide/running-queries#write-results) |
| [`05_from_row`](https://github.com/riipandi/kiseri/blob/main/crates/kiseri-sqlite/examples/05_from_row.rs) | `#[derive(FromRow)]` and its attributes | [Running queries](/guide/running-queries#decode-rows-into-a-struct) |
| [`06_transactions`](https://github.com/riipandi/kiseri/blob/main/crates/kiseri-sqlite/examples/06_transactions.rs) | Commit and rollback, a transaction you end yourself, savepoints | [Transactions](/guide/transactions) |
| [`07_raw_sql`](https://github.com/riipandi/kiseri/blob/main/crates/kiseri-sqlite/examples/07_raw_sql.rs) | `sql::raw`, `AssertSqlSafe`, bound values, `sql::id` | [Query builder](/guide/query-builder#raw-sql) |
| [`08_schema_and_introspection`](https://github.com/riipandi/kiseri/blob/main/crates/kiseri-sqlite/examples/08_schema_and_introspection.rs) | Create, alter, and drop tables and indexes, read the schema back | [Schema builders](/guide/schema) |
| [`09_migrations`](https://github.com/riipandi/kiseri/blob/main/crates/kiseri-sqlite/examples/09_migrations.rs) | A `Migrator` over SQL files and an inline migration: run, status, rollback | [Migrations](/guide/migrations) |
| [`10_streaming`](https://github.com/riipandi/kiseri/blob/main/crates/kiseri-sqlite/examples/10_streaming.rs) | Reading a result in chunks, and stopping early | [Running queries](/guide/running-queries#streams) |
| [`11_value_types`](https://github.com/riipandi/kiseri/blob/main/crates/kiseri-sqlite/examples/11_value_types.rs) | JSON, UUID, and date and time values | [Drivers](/guide/drivers#how-sqlite-stores-values) |

The last one needs the `json`, `uuid`, and `jiff` features of `kiseri-sqlite`:

```sh
cargo run -p kiseri-sqlite --example 11_value_types --features json,uuid,jiff
```

There are no Postgres examples yet. The query builder, transactions, schema builders, and migrations read the same on Postgres, with `PostgresDriver` in place of `SqliteDriver`: see [Drivers](/guide/drivers#postgres).
