---
title: Transactions and connections
description: "Run queries on one connection: a transaction in a closure, one you end yourself, a pinned connection, and what happens when a transaction is dropped."
---

# Transactions and connections

:::warning Unreleased
Transactions work in the repository on SQLite and Postgres. Nothing is released yet, and names can change before v0.1.0. See [Installation](/guide/installation#try-the-library).
:::

There are three ways to run queries on one connection:

| Method | Use it when |
| --- | --- |
| [`transaction().execute(..)`](/guide/transactions/closure) | The queries succeed or fail together, and you want the commit and the rollback handled for you |
| [`start_transaction`](/guide/transactions/manual) | You decide when to commit or roll back, or you need savepoints, an isolation level, or an access mode |
| [`connection`](/guide/transactions/connection) | The queries share session state, but need no transaction |

The snippets in this section run inside an `async fn` that returns `kiseri::Result<()>`. They use these tables on SQLite, and `run_statement` is the helper from [Running queries](/guide/running-queries#a-schema-to-run-against):

```rust
use kiseri_sqlite::SqliteDialect;
use kiseri::{Error, Kiseri};
use kiseri_sqlite::SqliteDriver;

let driver = SqliteDriver::in_memory()?;
run_statement(
    &driver,
    "create table wizard (id integer primary key, first_name text not null, last_name text not null)",
)
.await?;
run_statement(
    &driver,
    "create table owl (id integer primary key, name text not null unique, wizard_id integer references wizard (id))",
)
.await?;
let db = Kiseri::new(SqliteDialect::new(driver));
```

[When a transaction is dropped](/guide/transactions/dropped) covers a future that is cancelled and a transaction that goes out of scope without an end.
