---
title: Cancellation
description: What happens to a running query when its future or stream is dropped, and how to choose a CancelStrategy.
---

# Cancellation

In Rust, dropping a future is how you cancel it: a `tokio::time::timeout` that expires, a `select!` branch that loses, or a client that disconnects from your server all drop the future of the query that was running. The database does not know that. Left alone, it keeps working on a query that nobody waits for, and the connection comes back to the pool in an unknown state.

A `CancelStrategy` says what Kiseri does about it. It applies when the future of an execute method, or a [stream](/guide/running-queries/streams), is dropped before the query finishes.

| Strategy | What it does |
| --- | --- |
| `CancelQuery` (the default) | Asks the database to stop the query: `pg_cancel_backend` on Postgres, `KILL QUERY` on MySQL, `KILL` on SQL Server (it has no `KILL QUERY`), `sqlite3_interrupt` on SQLite and `interrupt` on DuckDB, `kill query` on ClickHouse. The connection is kept. Cancellation is best effort, so a write may still commit |
| `KillSession` | Ends the database session the query runs in, with its transaction and locks: `pg_terminate_backend` on Postgres, `KILL` on MySQL and SQL Server. The connection does not return to the pool. SQLite, DuckDB, and ClickHouse have no session to kill, so they behave like `CancelQuery` |
| `IgnoreQuery` | Stops waiting and lets the query finish on the server. The connection is not reused until it has finished |

## Choosing a strategy

Set the default for every query of an instance on the dialect, and override it for one query with `cancel_strategy` on the builder:

```rust
use kiseri_postgres::PostgresDialect;
use kiseri::{CancelStrategy, Kiseri};
use kiseri_postgres::PostgresDriver;

let driver = PostgresDriver::connect("postgres://hermione:crookshanks@db.example.com:5432/hogwarts")?;
let db = Kiseri::new(PostgresDialect::new(driver).cancel_strategy(CancelStrategy::KillSession));

let query = db
    .select_from("house")
    .select(["name"])
    .cancel_strategy(CancelStrategy::IgnoreQuery);
```

`kiseri_sqlite::SqliteDialect`, `kiseri_duckdb::DuckdbDialect`, `kiseri_mysql::MysqlDialect`, `kiseri_mysql::MariadbDialect`, `kiseri_mysql::AnyMysqlDialect`, and `kiseri_mssql::MssqlDialect` have the same `cancel_strategy` method.

## Postgres

The snippet creates its table with `run_statement`, the helper from [A schema to run against](/guide/running-queries#a-schema-to-run-against). A timeout is the usual way to cancel. This query sleeps for thirty seconds on the server. The timeout drops its future after 300 milliseconds, and `CancelQuery` stops the query on the server:

```rust
use std::time::Duration;

use kiseri_postgres::PostgresDialect;
use kiseri::{CancelStrategy, Kiseri, sql};
use kiseri_postgres::PostgresDriver;

let driver = PostgresDriver::connect("postgres://hermione:crookshanks@db.example.com:5432/hogwarts")?;
run_statement(&driver, "create table house (id int4 primary key, name text not null)").await?;
let db = Kiseri::new(PostgresDialect::new(driver));

let slow = db
    .select_from("house")
    .select(["name"])
    .and_where("id", ">", sql::raw("(select 0 from pg_sleep(30))"))
    .cancel_strategy(CancelStrategy::CancelQuery);

let outcome = tokio::time::timeout(Duration::from_millis(300), slow.execute()).await;
println!("timed out: {}", outcome.is_err());

let houses = db.select_from("house").select(["name"]).execute().await?;
println!("the next query ran: {} houses", houses.len());
```

```text
timed out: true
the next query ran: 0 houses
```

On a local server the cancelled query is gone from `pg_stat_activity` a moment after the timeout. The same check with `IgnoreQuery` shows the query still running until its sleep ends, and with `KillSession` shows the session gone.

How Postgres carries each strategy out:

- `CancelQuery` and `KillSession` run their `pg_*` call on a second connection from the same pool. The call has been delivered when it returns, and the cancelled connection is held until its query is over, so a late cancel cannot hit the next caller's query.
- When the pool is full and has no idle connection, there is no second connection to use: always the case for a pool of one, and whenever every connection is busy. The driver then sends a cancel request the `tokio-postgres` way instead, which opens a connection of its own and gets no acknowledgement. That connection uses the TLS connector you gave the builder, and has **no TLS** when you gave none. Because it cannot say when the cancel took effect, the connection is closed rather than reused. Leave a spare connection in the pool (a `max_size` above the number of queries you run at once) if that matters to you.
- Behind a [transaction pooler](/guide/drivers/official/postgres#transaction-pooler) the driver always sends that cancel request, for `KillSession` too, and closes the connection. Set `transaction_pooler(true)` for such a server: without it, a cancel can hit another client's query.
- The backend process id that the call needs is read once per connection, before the first query that may need it.
- A query that the server cancels, whoever asked, returns `Error::Cancelled` to a caller that is still waiting.

## MySQL {#mysql}

This section covers MariaDB too: the two share one driver.

`mysql_async` is not cancel-safe: a query future that is dropped leaves the connection one answer behind. So the MySQL driver runs each statement on a task of the tokio runtime it was built in, which owns the connection, and a dropped future leaves the task running while a cleanup task follows the strategy:

- `CancelQuery` sends `KILL QUERY <thread id>` from a second connection, taken from the pool or opened for the purpose when the pool is full, and waits for the statement to end. The connection is then reset and goes back to the pool.
- `KillSession` sends `KILL` and closes the connection.
- `IgnoreQuery` waits for the statement to finish, then resets the connection.
- A reset ends a transaction, and frees `get_lock` locks and temporary tables. When the `KILL` cannot be sent, or the cleanup takes more than 30 seconds, the connection is closed instead.
- A statement that the server interrupts is `Error::Cancelled` to a caller that is still waiting, whoever asked.

## SQL Server {#sql-server}

`tiberius` is not cancel-safe, and it cannot cancel a statement once its future is dropped. So the SQL Server driver runs each statement on a task of the tokio runtime that owns the connection, as the MySQL driver does, and a dropped future leaves the task while a cleanup follows the strategy:

- `CancelQuery` and `KillSession` both send `KILL <session id>` from a second connection and close the cancelled connection. SQL Server has no `KILL QUERY`, and it cannot stop one statement and keep the session, so `CancelQuery` does not keep the connection as it does elsewhere. The server rolls back the session's open transaction.
- `IgnoreQuery` waits for the statement to end, rolls back an open transaction, puts the isolation level back to read committed, and returns the connection to the pool.
- `KILL` needs the `ALTER ANY CONNECTION` permission, which `sysadmin` and `processadmin` members have. Without it the `KILL` fails, the connection is closed anyway, and the server stops the statement when it next writes to the closed socket.
- A statement that the server kills (error 596) is `Error::Cancelled` to a caller that is still waiting, whoever asked.

## ClickHouse {#clickhouse}

Each statement is an HTTP request with an id of its own, and there is no session to keep. `CancelQuery` and `KillSession` both close the request and send `kill query` for that id. `IgnoreQuery` lets the statement finish. An `update` that has started is a mutation, which the server finishes on its own whichever you choose.

## SQLite

SQLite has one connection, so a cancelled query keeps everyone else waiting until it is dealt with. `CancelQuery` and `KillSession` call `InterruptHandle::interrupt` until the worker thread is done with the statement, and keep the connection busy meanwhile. `IgnoreQuery` lets the statement finish. SQLite rolls back an interrupted write, and the whole transaction when the write ran inside one.

## DuckDB

DuckDB works as SQLite does: one connection, so a cancelled query keeps everyone else waiting until it is dealt with. `CancelQuery` and `KillSession` call DuckDB's `interrupt` until the worker thread is done with the statement, and keep the connection busy meanwhile. `IgnoreQuery` lets the statement finish. An interrupt inside a transaction aborts the transaction, as any error does on DuckDB: see [DuckDB transactions](/guide/drivers/official/duckdb#transactions).

## Cancelling inside a transaction

A query future that is dropped in the middle of a [transaction](/guide/transactions/dropped) aborts the transaction, whatever the strategy. The connection goes with the query, because nobody knows what state the transaction is in. Later queries on it return `Error::TransactionAborted`.

## Streams

Dropping a stream before its last row cancels the query the same way. The stream holds its connection until it ends or is dropped, so dropping it is also how you give the connection back:

```rust
use futures_util::StreamExt;

db.insert_into("house").values([("id", 1.into()), ("name", "Gryffindor".into())]).execute_result().await?;
let mut names = db.select_from("house").select(["name"]).stream(100);
let first = names.next().await;
println!("got a row: {}", first.is_some());
drop(names);
println!("{} house after the drop", db.select_from("house").select_all().execute().await?.len());
```

```text
got a row: true
1 house after the drop
```
