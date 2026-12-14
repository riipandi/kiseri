---
title: Running queries
description: "Run a query on SQLite or Postgres: connect, the tables the examples use, and the pages for the execute methods, reading rows, FromRow, and streams."
---

# Running queries

:::warning Unreleased
Running queries works in the repository on SQLite and Postgres. Nothing is released yet: the crates on crates.io (0.0.0) have no API, so you need a [local checkout](/guide/installation#try-the-library). Names and signatures can change before v0.1.0.
:::

A builder that you `compile()` gives SQL text. The same builder, on an instance that holds a driver, runs the query. This section covers the execute methods, reading rows, `#[derive(FromRow)]`, and streams. [Transactions](/guide/transactions), [drivers](/guide/drivers), [errors](/guide/operations/errors), and [cancellation](/guide/operations/cancellation) have their own pages.

The snippets in this section run inside an `async fn` that returns `kiseri::Result<()>`. The SQLite driver needs no async runtime; the Postgres driver runs on the runtime you give it ([Postgres driver](/guide/drivers/official/postgres)).

| Page | Read it when |
| --- | --- |
| [The execute methods](/guide/running-queries/execute) | You pick between `execute`, `execute_take_first`, `execute_as`, `execute_result`, and `stream`, or read how many rows a write changed |
| [Reading a row](/guide/running-queries/rows) | You read a column by name or position, and want to know what each type converts to |
| [Decode rows into a struct](/guide/running-queries/from-row) | You derive `FromRow` and map columns to fields, with its attributes |
| [Streams](/guide/running-queries/streams) | A result is too large to hold in memory |

## Connect

A dialect takes a driver, and `Kiseri::new` takes the dialect. `Kiseri` is cheap to clone and can be shared across threads.

```rust
use kiseri::Kiseri;
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

let driver = SqliteDriver::in_memory()?;
let db = Kiseri::new(SqliteDialect::new(driver.clone()));
```

For Postgres, build the instance from `PostgresDriver::connect(url)` and `PostgresDialect::new` the same way: see [Postgres driver](/guide/drivers/official/postgres).

## A schema to run against

The examples use these two tables. Create them with the [schema builders](/guide/schema), a [migration](/guide/migrations), or your database's own tool (`sqlite3`, `psql`):

```sql
create table house (id integer primary key, name text not null unique);
create table wizard (
  id integer primary key,
  first_name text not null,
  last_name text not null,
  house_id integer references house (id),
  wand text
);
```

To run a statement like these from Rust, for example to set up a test database, hand it to the driver:

```rust
use kiseri::driver::Driver;
use kiseri::operation_node::{RawNode, RootNode};
use kiseri::{CompiledQuery, QueryId};

async fn run_statement(driver: &impl Driver, sql: &'static str) -> kiseri::Result<()> {
    let query = CompiledQuery {
        sql: sql.to_owned(),
        parameters: Vec::new(),
        query: RootNode::Raw(RawNode::new(sql, Vec::new())),
        query_id: QueryId::new(),
    };
    let mut connection = driver.acquire_connection().await?;
    connection.execute_query(&query).await?;
    driver.release_connection(connection).await
}

run_statement(&driver, "create table house (id integer primary key, name text not null unique)").await?;
run_statement(
    &driver,
    "create table wizard (id integer primary key, first_name text not null, last_name text not null, house_id integer references house (id), wand text)",
)
.await?;
```

## Without a driver

A dialect made with `compile_only()` has no driver. It compiles queries, and running one returns `Error::NoDriver`:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());
let error = db.select_from("wizard").select_all().execute().await.unwrap_err();
println!("{error}");
```

```text
the dialect has no driver; it can compile queries but not run them
```

## Next

- [Transactions and connections](/guide/transactions) for several queries that succeed or fail together.
- [Errors](/guide/operations/errors) for the `Error` variants and how to match on a database failure.
