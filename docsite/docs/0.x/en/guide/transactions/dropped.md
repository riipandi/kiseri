---
title: When a transaction is dropped
description: "What happens when a transaction or its future is dropped: the rollback, aborted queries, the outer instance, and streams that hold the connection."
---

# When a transaction is dropped

The snippets use the `wizard` and `owl` tables and the `db` from [the setup on the overview](/guide/transactions), and run inside an `async fn` that returns `kiseri::Result<()>`.

A destructor cannot await, so a dropped transaction is rolled back by the driver, in the background, before its connection is used again.

- **A `ControlledTransaction` dropped before `commit` or `rollback` is rolled back.** The rollback happens before its connection is used again. This holds even if a builder made from the transaction is still around. On Postgres the rollback runs as a task on the driver's `Runtime`. On MySQL a task on the tokio runtime the driver was built in resets the connection, which rolls the transaction back, before the pool hands it out again. A runtime that cannot run it (a `TokioRuntime` built and dropped outside any tokio runtime, say) closes the connection instead, and the server rolls back. A task that stalls is closed after 30 seconds, and its connection is never reused.
- **Dropping the future of `transaction().execute(..)` rolls back too.**
- **A query whose future is dropped in the middle of running aborts the transaction.** The connection goes with the query, because nobody knows what state it is in. Later queries return `Error::TransactionAborted`. See [Cancellation](/guide/operations/cancellation).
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

## The outer instance inside a transaction

`db` inside a `transaction` closure is still the outer instance, not the transaction. What that does depends on the driver:

- SQLite and DuckDB have one connection. The outer query waits for it, and returns `Error::ConnectionBusy` after the driver's acquire timeout (5 seconds by default) instead of waiting forever.
- Postgres, MySQL, and SQL Server take another connection from the pool. That query runs outside the transaction, so it sees only committed data.

Use `trx` for anything that belongs to the transaction.

## Streams hold the connection

A [stream](/guide/running-queries/streams) keeps the transaction's connection until it ends or is dropped, and the transaction's other queries wait for it. Finish or drop the stream before you run the next query. A stream that ends on a database error gives the connection back when you read it to `None`, and so does one that stops on a row `stream_as` cannot decode: that poll reads and discards the rest of the result first. Dropping either stream right after its error, without that last poll, cancels the query and aborts the transaction. `commit` and `rollback` also wait for running queries, so awaiting `commit` while you still hold a stream waits forever.

```rust
use futures_util::StreamExt;

db.insert_into("owl").values([("name", "Errol".into())]).execute_result().await?;
let count = db
    .transaction().execute(async |trx| {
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
