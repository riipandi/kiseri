---
title: The driver contracts
description: "The Driver, DatabaseConnection, and QueryResult contracts: what each method must do, how transactions, before_query, abort_query, streaming, and errors work."
---

# The driver contracts

A driver is two types: one that implements `Driver` and hands out connections, and one that implements `DatabaseConnection` and runs queries. Both are object-safe, and every method that waits returns a boxed future, `BoxFuture<'a, T>`, so Kiseri can hold an `Arc<dyn Driver>` and a program can pick a driver at run time. `BoxStream` is the same for a stream.

## `Driver`

| Method | What it must do |
| --- | --- |
| `acquire_connection()` | Wait for a free connection and return it as a `Box<dyn DatabaseConnection>`. A driver with one connection, or a full pool, fails the wait with `Error::ConnectionBusy` after a timeout of its own: the core has no timer, so no timeout can live there |
| `release_connection(connection)` | Take the connection back after the executor is done with it |
| `keeps_session()` | Whether a connection keeps one database session for its whole life. The default is `true`. Return `false` behind a transaction pooler, and the migrator refuses to run, since its lock lives in the session |

A connection can be dropped without a `release_connection` call: a query that the caller cancelled drops its future, and the future owns the connection. So tie availability to the connection value, not only to the release call. In SQLite, holding the connection value holds the single connection, and dropping the value frees it, so a cancelled query never leaves the next caller waiting for ever.

`NoDriver` is the driver of a `compile_only()` dialect: `acquire_connection` returns `Error::NoDriver`. It shows the smallest `Driver`.

## `QueryResult`

Every query returns a `QueryResult`:

| Field | Holds |
| --- | --- |
| `rows` | The rows of a `select`, or of a write with `returning`. Build each with `Row::new(columns, values)`, where `columns` is an `Arc<[String]>` shared by the rows of one result |
| `num_affected_rows` | The rows an `insert`, `update`, or `delete` changed, or `None` when the driver cannot say |
| `insert_id` | The id of the last inserted row, for a database that reports one (SQLite's `rowid`). Postgres reports none, and says so with `None` |

The values of `CompiledQuery::parameters` are `Value`s in placeholder order. Bind each as the database's own type, and fail with an `Error::Driver` that carries the reason as its source when a value does not fit, as the Postgres driver does. A `Value` variant behind a feature (`Json`, `Uuid`, `Date`, `Time`, `DateTime`, `Timestamp`) exists only when that feature is on, and a driver turns it on by forwarding the feature.

## `DatabaseConnection`

| Method | What it must do |
| --- | --- |
| `execute_query(query)` | Run `query` and return every row and its counts |
| `stream_query(query, chunk_size)` | Run `query` and yield its rows as a stream of `QueryResult`, each chunk holding at most `chunk_size` rows |
| `begin_transaction(settings)` | Start a transaction with the `TransactionSettings` (isolation level and access mode, each optional). A database that has no such settings ignores them |
| `commit_transaction()` | Commit the open transaction. When the database already ended it, return `Error::TransactionAborted` instead of committing |
| `rollback_transaction()` | Roll the open transaction back |
| `before_query(strategy)` | Prepare what the cancel strategy needs. The default does nothing |
| `abort_query(self: Box<Self>, strategy)` | Cancel a query whose future or stream was dropped. The default drops the connection |
| `transaction_ended()` | Whether the database ended the open transaction on its own. The default is `false` |

### Transactions

The executor calls `begin_transaction`, runs the queries, and ends with `commit_transaction` or `rollback_transaction`. Savepoints are ordinary statements, so they reach `execute_query`.

A connection that is dropped while a transaction is open must roll it back before anyone uses the connection again, and `Drop` cannot await. SQLite queues the rollback on its worker thread. Postgres hands the pooled connection to a task that rolls back first. Whatever you do, do it before the connection is available again.

Set your "in a transaction" mark before the `BEGIN` statement is sent, not after. A `begin_transaction` future that is dropped half-way then still gets its cleanup.

A database that ends a transaction on its own after a failed statement, as SQLite does after some errors, returns `true` from `transaction_ended`, and the executor marks the transaction aborted. A database that refuses every command until the transaction ends, as Postgres does, needs no override, but its commit needs care: a bare `commit` in a failed Postgres transaction succeeds as a rollback. The driver sends `select 1; commit` instead, and turns the error `25P02` (`in_failed_sql_transaction`) into `Error::TransactionAborted`.

### `before_query` and `abort_query`

`before_query` runs before each query with the `CancelStrategy` that applies if the query is dropped: `IgnoreQuery`, `CancelQuery` (the default of a dialect), or `KillSession`. Use it to prepare what the strategy needs. The Postgres driver reads the backend process id once per connection, and only for the strategies that cancel.

`abort_query` runs instead of `release_connection` when the future or stream that was running a query is dropped before it finished. It takes the connection with it, and it cannot wait. Start the cancellation the strategy asks for, and keep the connection out of use until that is done, because a late cancel must not hit the next caller's query. The default drops the connection, which is right for `IgnoreQuery` when dropping a connection frees it. [Cancellation](/guide/operations/cancellation) shows what a user sees.

### Streaming

`stream_query` yields `Result<QueryResult>` chunks. Three rules from the shared tests:

- A statement that returns no rows yields one chunk with no rows and its `num_affected_rows`.
- An error ends the stream after it is yielded, and a `select` that matches no row ends the stream without a chunk.
- The connection stays busy until the stream ends or is dropped. Dropping it in the middle is a cancellation: the executor gives the connection to `abort_query`.

### Errors

Map each failure to the `Error` variant that says what happened, so a caller can match on it:

| The failure | Return |
| --- | --- |
| The database rejected the query: a syntax error, a missing table, a constraint | `Error::Database(Arc<dyn DatabaseError>)`. Implement `DatabaseError` for your database's error: `message`, and where the database reports them `code`, `constraint`, and `table`, plus `kind` and `as_any` |
| A wait for a connection ran out | `Error::ConnectionBusy` |
| The database cancelled the query (Postgres's `query_canceled`, SQLite's interrupt) | `Error::Cancelled` |
| A transaction was ended by the database, or `commit` found it so | `Error::TransactionAborted` |
| A column holds a type that `Value` cannot, or a value fails to convert | `Error::Decode { column, message }`, naming the column |
| Anything else: I/O, a closed connection, a pool error, a value that cannot be bound | `Error::Driver(Arc<dyn Error + Send + Sync>)`, with the cause as the source |

`DatabaseError::kind` returns a `DatabaseErrorKind`: `UniqueViolation` (a primary key violation too), `ForeignKeyViolation`, `NotNullViolation`, `CheckViolation`, or `Other`. The enum is `#[non_exhaustive]`. Postgres maps SQLSTATEs and SQLite maps extended result codes; do the same with your database's codes. [Errors](/guide/operations/errors#databaseerror) shows what a user does with them, and `as_any` lets them downcast to your own type.

## A sketch

This is a sketch, not a working driver: `Client` stands for your database's client library and its methods are left for you to write. It follows the contracts above, and it compiles against the repository's `kiseri` with the stand-in in place.

```rust
use std::any::Any;
use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex};

use kiseri::driver::{
    BoxFuture, BoxStream, CancelStrategy, DatabaseConnection, Driver, QueryResult, TransactionSettings,
};
use kiseri::{CompiledQuery, DatabaseError, DatabaseErrorKind, Error, Result, Row, Value};

// Stand-in for your database's client library.
struct Client;

struct Reply {
    columns: Arc<[String]>,
    rows: Vec<Vec<Value>>,
    changed: u64,
}

#[derive(Debug)]
struct ClientError {
    code: String,
    message: String,
}

impl Client {
    async fn run(&mut self, sql: &str, parameters: &[Value]) -> std::result::Result<Reply, ClientError> {
        todo!("send the statement and bind the parameters")
    }
}

// The error the database reported, in the shape `Error::Database` takes.
#[derive(Debug)]
struct OwlDbError(ClientError);

impl fmt::Display for OwlDbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (code {})", self.0.message, self.0.code)
    }
}

impl std::error::Error for OwlDbError {}

impl DatabaseError for OwlDbError {
    fn message(&self) -> &str {
        &self.0.message
    }

    fn code(&self) -> Option<&str> {
        Some(&self.0.code)
    }

    fn kind(&self) -> DatabaseErrorKind {
        match self.0.code.as_str() {
            "unique" => DatabaseErrorKind::UniqueViolation,
            "foreign_key" => DatabaseErrorKind::ForeignKeyViolation,
            "not_null" => DatabaseErrorKind::NotNullViolation,
            "check" => DatabaseErrorKind::CheckViolation,
            _ => DatabaseErrorKind::Other,
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

fn database_error(error: ClientError) -> Error {
    Error::Database(Arc::new(OwlDbError(error)))
}

pub struct OwlDriver {
    idle: Mutex<VecDeque<Client>>,
}

impl Driver for OwlDriver {
    fn acquire_connection(&self) -> BoxFuture<'_, Result<Box<dyn DatabaseConnection>>> {
        Box::pin(async move {
            // A real driver waits here, and gives up with `ConnectionBusy` after its own timeout.
            let client = self.idle.lock().unwrap().pop_front().ok_or(Error::ConnectionBusy)?;
            Ok(Box::new(OwlConnection { client, in_transaction: false }) as Box<dyn DatabaseConnection>)
        })
    }

    fn release_connection(&self, _connection: Box<dyn DatabaseConnection>) -> BoxFuture<'_, Result<()>> {
        // Put the client back in `idle`. Do the same when a connection is dropped without being released.
        Box::pin(async move { Ok(()) })
    }
}

struct OwlConnection {
    client: Client,
    in_transaction: bool,
}

impl DatabaseConnection for OwlConnection {
    fn execute_query<'a>(&'a mut self, query: &'a CompiledQuery) -> BoxFuture<'a, Result<QueryResult>> {
        Box::pin(async move {
            let reply = self.client.run(&query.sql, &query.parameters).await.map_err(database_error)?;
            let rows = reply
                .rows
                .into_iter()
                .map(|values| Row::new(Arc::clone(&reply.columns), values))
                .collect();
            Ok(QueryResult { rows, num_affected_rows: Some(reply.changed), insert_id: None })
        })
    }

    fn stream_query<'a>(
        &'a mut self,
        _query: &'a CompiledQuery,
        _chunk_size: usize,
    ) -> BoxStream<'a, Result<QueryResult>> {
        todo!("yield one QueryResult per chunk of at most chunk_size rows")
    }

    fn begin_transaction(&mut self, _settings: TransactionSettings) -> BoxFuture<'_, Result<()>> {
        // Mark first: a future dropped half-way must still be rolled back.
        self.in_transaction = true;
        Box::pin(async move { self.client.run("begin", &[]).await.map(drop).map_err(database_error) })
    }

    fn commit_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            self.client.run("commit", &[]).await.map_err(database_error)?;
            self.in_transaction = false;
            Ok(())
        })
    }

    fn rollback_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            let result = self.client.run("rollback", &[]).await.map(drop).map_err(database_error);
            self.in_transaction = false;
            result
        })
    }

    fn before_query(&mut self, _strategy: CancelStrategy) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move { Ok(()) })
    }

    fn abort_query(self: Box<Self>, _strategy: CancelStrategy) {
        // Start the cancellation, and keep `self.client` out of use until it is done.
    }
}
```

A driver for a database with no network, such as an embedded one, is simpler: SQLite keeps its one connection on a thread of its own and sends it commands, so the future never blocks the caller's executor. A driver for a client library that is already async can run on the caller's executor, and one that needs a timer or a spawned task should take a runtime from the user, as Postgres does with its [`Runtime`](/guide/drivers/official/postgres#another-runtime).
