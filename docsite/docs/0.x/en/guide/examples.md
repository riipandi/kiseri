---
title: Examples
description: Runnable examples grouped by topic, from a first query to joins, transactions, schema builders, and migrations, and how to run them.
---

# Examples

:::warning Unreleased
The examples build against the repository. Nothing is released yet, and names can change before v0.1.0. See [Installation](/guide/installation#try-the-library).
:::

The repository ships runnable examples in [`examples/`](https://github.com/riipandi/kiseri/tree/main/examples), one crate per folder. Each SQLite example opens an in-memory database, builds its own tables, and prints what it does, so you can read the code and the output side by side. Every example is also a package named `example-<folder>`, and its folder has a `README.md` with a sample of the output.

Clone the repository and run an example from anywhere inside it:

```sh
git clone https://github.com/riipandi/kiseri
cd kiseri
cargo run -p example-sqlite-basic
```

The groups go from basic to advanced, and the order inside a group is a suggestion. The Database column says what an example runs on. The one Postgres example, `postgres-basic`, reads `DATABASE_URL` and prints a skip line without it; the query builder, schema builders, and migrations read the same on Postgres as in the SQLite examples, with `PostgresDriver` in place of `SqliteDriver` ([Postgres driver](/guide/drivers/official/postgres)).

## Getting started

| Example | What you learn | Database | Guide |
| --- | --- | --- | --- |
| [`sqlite-basic`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-basic/src/main.rs) | Open a database, create a table, insert rows, select them, and read values from a `Row`. | SQLite | [Running queries](/guide/running-queries) |
| [`postgres-basic`](https://github.com/riipandi/kiseri/blob/main/examples/postgres-basic/src/main.rs) | Connect to Postgres, then create a table, insert rows, and select them into a struct inside one transaction. It prints a skip line without `DATABASE_URL`. | Postgres | [Postgres driver](/guide/drivers/official/postgres) |

## Queries

| Example | What you learn | Database | Guide |
| --- | --- | --- | --- |
| [`sqlite-filtering-and-sorting`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-filtering-and-sorting/src/main.rs) | Filter with `and_where`, sort, page with `limit` and `offset`, and fetch a single row. | SQLite | [Query builder](/guide/query-builder) |
| [`sqlite-joins`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-joins/src/main.rs) | Join tables with aliases, keep unmatched rows with a left join, and group with `having`. | SQLite | [Query builder](/guide/query-builder) |
| [`sqlite-insert-update-delete`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-insert-update-delete/src/main.rs) | Write rows, get generated values back with `returning`, and read the counts a write reports. | SQLite | [Running queries](/guide/running-queries/execute#write-results) |
| [`sqlite-raw-sql`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-raw-sql/src/main.rs) | Choose the right way to write raw SQL, bind or quote anything that comes from outside, and run a whole statement with `execute`. | SQLite | [Query builder](/guide/query-builder/raw-sql) |

## Rows and types

| Example | What you learn | Database | Guide |
| --- | --- | --- | --- |
| [`sqlite-from-row`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-from-row/src/main.rs) | Decode rows into your own structs with `#[derive(FromRow)]` and its field attributes. | SQLite | [Running queries](/guide/running-queries/from-row) |
| [`sqlite-typed-queries`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-typed-queries/src/main.rs) | Query through `#[derive(Table)]` handles that check a filter's value type, join over them, and insert and update through the generated structs. | SQLite | [Typed queries](/guide/typed-queries) |
| [`sqlite-value-types`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-value-types/src/main.rs) | Store JSON, UUID, and date and time values, and read them back as Rust types. | SQLite | [SQLite driver](/guide/drivers/official/sqlite#how-sqlite-stores-values) |

## Transactions and streaming

| Example | What you learn | Database | Guide |
| --- | --- | --- | --- |
| [`sqlite-transactions`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-transactions/src/main.rs) | Commit or roll back in a closure, or end a transaction yourself and use a savepoint. | SQLite | [Transactions](/guide/transactions) |
| [`sqlite-streaming`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-streaming/src/main.rs) | Read a large result in chunks with `stream`, and stop early. | SQLite | [Running queries](/guide/running-queries/streams) |

## Schema and migrations

| Example | What you learn | Database | Guide |
| --- | --- | --- | --- |
| [`sqlite-schema-and-introspection`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-schema-and-introspection/src/main.rs) | Create, alter, and drop tables and indexes, then read the schema back. | SQLite | [Schema builders](/guide/schema) |
| [`sqlite-migrations`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-migrations/src/main.rs) | Run SQL migration files and one inline migration, check `status`, and roll back a batch. | SQLite | [Running migrations](/guide/migrations/running) |
| [`sqlite-embedded-sql-migrations`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-embedded-sql-migrations/src/main.rs) | Compile SQL migrations into the binary with `migrations!`, so it needs no files at run time. | SQLite | [Rust migrations](/guide/migrations/rust#embed-a-folder-with-migrations) |
| [`sqlite-embedded-rust-migrations`](https://github.com/riipandi/kiseri/blob/main/examples/sqlite-embedded-rust-migrations/src/main.rs) | Embed Rust migrations, one of them running raw DDL, and a SQL file from one folder with `migrations!`. | SQLite | [Rust migrations](/guide/migrations/rust) |

## Tooling

| Example | What you learn | Database | Guide |
| --- | --- | --- | --- |
| [`cli-migrate-runner`](https://github.com/riipandi/kiseri/blob/main/examples/cli-migrate-runner/src/main.rs) | A `migrate` binary that lets `kiseri migration:run` and `kiseri seed:run` reach Rust migrations and seeds through a runner. | None | [The `kiseri` command](/guide/cli/migrations#rust-migrations) |

`cli-migrate-runner` is not a database walkthrough. It is the `migrate` binary that [Rust migrations through a runner](/guide/cli/migrations#rust-migrations) describe, and the CLI tests use it as their runner; run it with `cargo run -p example-cli-migrate-runner -- migration:status`.

To add an example, see [Contributing](/guide/contributing) (the "Adding an example" section).
