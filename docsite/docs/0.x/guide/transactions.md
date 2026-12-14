---
title: Transactions and connections
description: Run queries in a transaction with a closure or by hand, use savepoints and isolation levels, pin one connection, and know what happens when a transaction is dropped.
---

# Transactions and connections

:::warning Unreleased
Transactions work in the repository on SQLite and Postgres. Nothing is released yet, and names can change before v0.1.0. See [Installation](/guide/installation#try-the-library).
:::

There are three ways to run queries on one connection:

| Method | Use it when |
| --- | --- |
| [`transaction`](#a-transaction-in-a-closure) | The queries succeed or fail together, and you want the commit and the rollback handled for you |
| [`start_transaction`](#a-transaction-you-end-yourself) | You decide when to commit or roll back, or you need savepoints, an isolation level, or an access mode |
| [`connection`](#one-connection-without-a-transaction) | The queries share session state, but need no transaction |

The snippets run inside an `async fn` that returns `kiseri::Result<()>`. They use these tables on SQLite, and `run_statement` is the helper from [Running queries](/guide/running-queries#a-schema-to-run-against):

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

## A transaction in a closure

`transaction` takes an async closure. It begins a transaction, runs the closure with a handle to it, and ends it for you: `Ok` commits and `Err` rolls back. The call returns the closure's value or its error.

```rust
let id = db
    .transaction(async |trx| {
        let harry = trx
            .insert_into("wizard")
            .values([("first_name", "Harry".into()), ("last_name", "Potter".into())])
            .returning("id")
            .execute_take_first_or_throw()
            .await?;
        let id: i64 = harry.get("id")?;
        trx.insert_into("owl")
            .values([("name", "Hedwig".into()), ("wizard_id", id.into())])
            .execute_result()
            .await?;
        Ok::<_, Error>(id)
    })
    .await?;
println!("wizard {id} has an owl");
```

```text
wizard 1 has an owl
```

`trx` starts queries the way `db` does: `trx.select_from(..)`, `trx.insert_into(..)`, and so on, and every one of them runs on the transaction's connection. The closure's error type must implement `From<kiseri::Error>`, so `?` works on every Kiseri call. Closures need Rust 1.85 or later, and Kiseri itself needs 1.100. When the closure ends in `Ok(..)`, Rust cannot infer the error type, so annotate it, as `Ok::<_, Error>(id)` does above.

A failure rolls everything back. The second insert breaks the unique constraint on `owl.name`, so the first one goes too:

```rust
let result = db
    .transaction(async |trx| {
        trx.insert_into("owl").values([("name", "Errol".into())]).execute_result().await?;
        trx.insert_into("owl").values([("name", "Errol".into())]).execute_result().await?;
        Ok::<_, Error>(())
    })
    .await;
println!("{}", result.unwrap_err());
let errol = db.select_from("owl").select(["name"]).and_where("name", "=", "Errol").execute().await?;
println!("{} rows named Errol", errol.len());
```

```text
database error: UNIQUE constraint failed: owl.name (code 2067)
0 rows named Errol
```

Your own error type works when it converts from `kiseri::Error`. Returning it rolls back:

```rust
#[derive(Debug)]
enum SortingError {
    Database(Error),
    TooBrave,
}

impl From<Error> for SortingError {
    fn from(error: Error) -> Self {
        Self::Database(error)
    }
}

let result: Result<(), SortingError> = db
    .transaction(async |trx| {
        trx.insert_into("owl").values([("name", "Pigwidgeon".into())]).execute_result().await?;
        Err(SortingError::TooBrave)
    })
    .await;
println!("{result:?}");
```

```text
Err(TooBrave)
```

An error from beginning or committing the transaction converts into the closure's error type the same way.

## A transaction you end yourself

`start_transaction` returns a builder. Set an isolation level or an access mode if you want one, and `execute` it to begin. You get a `ControlledTransaction` that you commit or roll back.

```rust
let trx = db.start_transaction().execute().await?;
trx.insert_into("owl").values([("name", "Pigwidgeon".into())]).execute_result().await?;
trx.savepoint("after_pigwidgeon").await?;
trx.insert_into("owl").values([("name", "Errol".into())]).execute_result().await?;
trx.rollback_to_savepoint("after_pigwidgeon").await?;
trx.release_savepoint("after_pigwidgeon").await?;
trx.commit().await?;

let owls = db.select_from("owl").select(["name"]).order_by("id").execute().await?;
println!("{:?}", owls.iter().map(|owl| owl.get::<String>("name")).collect::<Vec<_>>());
println!("committed: {}", trx.is_committed());
let error = trx.select_from("owl").select_all().execute().await.unwrap_err();
println!("{error}");
```

```text
[Ok("Hedwig"), Ok("Pigwidgeon")]
committed: true
the transaction is already committed
```

| Method | What it does |
| --- | --- |
| `commit()` | Commits and gives the connection back |
| `rollback()` | Rolls back and gives the connection back, even when the rollback itself fails |
| `savepoint(name)` | Creates a savepoint. The name is quoted as an identifier, so it cannot carry SQL |
| `rollback_to_savepoint(name)` | Undoes what happened after the savepoint and keeps the savepoint |
| `release_savepoint(name)` | Drops the savepoint and keeps the changes made since |
| `is_committed()`, `is_rolled_back()` | Where the transaction is. `is_rolled_back` is also true after the database aborted it |

After `commit`, the transaction accepts no queries: they return `Error::TransactionCommitted`. After `rollback`, or after the database ended the transaction itself, they return `Error::TransactionAborted`. If the database rolled back when you asked it to commit, `commit` returns `Error::TransactionAborted` too. Any other commit failure leaves the transaction active, so you can still roll it back.

### Isolation level and access mode (Postgres)

`set_isolation_level` takes an `IsolationLevel` (`ReadUncommitted`, `ReadCommitted`, `RepeatableRead`, `Serializable`, or `Snapshot`), and `set_access_mode` takes an `AccessMode` (`ReadOnly` or `ReadWrite`). On Postgres they start the transaction with `start transaction isolation level .. read only`. Postgres has no `Snapshot` level and answers with a syntax error. SQLite ignores both settings and begins a plain transaction.

This snippet runs on Postgres. It creates a `house` table first, with the same `run_statement` helper:

```rust
use kiseri_postgres::PostgresDialect;
use kiseri::{AccessMode, IsolationLevel, Kiseri};
use kiseri_postgres::PostgresDriver;

let driver = PostgresDriver::connect("postgres://hermione:crookshanks@db.example.com:5432/hogwarts")?;
run_statement(&driver, "create table house (id int4 primary key, name text not null unique)").await?;
let db = Kiseri::new(PostgresDialect::new(driver));

let trx = db
    .start_transaction()
    .set_isolation_level(IsolationLevel::Serializable)
    .set_access_mode(AccessMode::ReadOnly)
    .execute()
    .await?;
let houses = trx.select_from("house").select_all().execute().await?;
println!("{} houses", houses.len());
let error = trx
    .insert_into("house")
    .values([("id", 1.into()), ("name", "Ravenclaw".into())])
    .execute_result()
    .await
    .unwrap_err();
println!("{error}");
trx.rollback().await?;
```

```text
0 houses
database error: ERROR: cannot execute INSERT in a read-only transaction
```

After a failed statement, Postgres refuses every command in that transaction until it ends (SQLSTATE `25P02`), so roll back and start again. `is_rolled_back()` stays false until you do, because the transaction is still open on the server.

## One connection without a transaction

`connection` runs a closure on one connection and gives it back afterwards. The queries share the session, so a `set` command, a temporary table, or an advisory lock stays visible to the next query, and they run one at a time:

```rust
let rows = db
    .connection(async |conn| conn.select_from("owl").select(["name"]).execute().await)
    .await?;
println!("{} owls", rows.len());
```

```text
2 owls
```

## What happens when a transaction is dropped

A destructor cannot await, so a dropped transaction is rolled back by the driver, in the background, before its connection is used again.

- **A `ControlledTransaction` dropped before `commit` or `rollback` is rolled back.** The rollback happens before its connection is used again. This holds even if a builder made from the transaction is still around. On Postgres the rollback runs as a task on the driver's `Runtime`. A runtime that cannot run it (a `TokioRuntime` built and dropped outside any tokio runtime, say) closes the connection instead, and the server rolls back. A task that stalls is closed after 30 seconds, and its connection is never reused.
- **Dropping the future of `transaction` rolls back too.**
- **A query whose future is dropped in the middle of running aborts the transaction.** The connection goes with the query, because nobody knows what state it is in. Later queries return `Error::TransactionAborted`. See [Cancellation](/guide/cancellation).
- **A builder or stream that outlives its transaction** returns `Error::TransactionCommitted` or `Error::TransactionAborted` when it runs.

```rust
{
    let trx = db.start_transaction().execute().await?;
    trx.insert_into("owl").values([("name", "Crookshanks".into())]).execute_result().await?;
}
let crookshanks = db.select_from("owl").select(["name"]).and_where("name", "=", "Crookshanks").execute().await?;
println!("{} rows named Crookshanks", crookshanks.len());
```

```text
0 rows named Crookshanks
```

### The outer instance inside a transaction

`db` inside a `transaction` closure is still the outer instance, not the transaction. What that does depends on the driver:

- SQLite has one connection. The outer query waits for it, and returns `Error::ConnectionBusy` after the driver's acquire timeout (5 seconds by default) instead of waiting forever.
- Postgres takes another connection from the pool. That query runs outside the transaction, so it sees only committed data.

Use `trx` for anything that belongs to the transaction.

### Streams hold the connection

A [stream](/guide/running-queries#streams) keeps the transaction's connection until it ends or is dropped, and the transaction's other queries wait for it. Finish or drop the stream before you run the next query. `commit` and `rollback` also wait for running queries, so awaiting `commit` while you still hold a stream waits forever.

```rust
use futures_util::StreamExt;

db.insert_into("owl").values([("name", "Errol".into())]).execute_result().await?;
let count = db
    .transaction(async |trx| {
        let mut names = trx.select_from("owl").select(["name"]).stream(100);
        let mut count = 0;
        while let Some(row) = names.next().await {
            row?;
            count += 1;
        }
        drop(names);
        trx.delete_from("owl").and_where("name", "=", "Errol").execute_result().await?;
        Ok::<_, Error>(count)
    })
    .await?;
println!("{count} owls streamed, then one deleted");
```

```text
3 owls streamed, then one deleted
```
