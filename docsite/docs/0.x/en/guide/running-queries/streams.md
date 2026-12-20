---
title: Streams
description: Read a large result one row at a time with stream and stream_as, what a stream holds, and what dropping it does.
---

# Streams

The snippets use the `house` and `wizard` tables and the `db` from [the overview](/guide/running-queries); `run_statement` is the helper from [A schema to run against](/guide/running-queries#a-schema-to-run-against). They run inside an `async fn` that returns `kiseri::Result<()>`.

`stream(chunk_size)` runs the query and yields its rows one at a time instead of collecting them. `stream_as::<T>(chunk_size)` decodes each row as `T`. Both return a `futures_core::Stream` of `Result` items. Add `futures-util` (or any crate with a `next` for streams) to read one:

```rust
use futures_util::StreamExt;
use kiseri::FromRow;

#[derive(Debug, FromRow)]
struct WizardName {
    first_name: String,
}

let mut rows = db.select_from("wizard").select(["first_name"]).order_by("id").stream(100);
while let Some(row) = rows.next().await {
    println!("{}", row?.get::<String>("first_name")?);
}

let mut names = db.select_from("wizard").select(["first_name"]).order_by("id").stream_as::<WizardName>(2);
while let Some(name) = names.next().await {
    println!("{:?}", name?);
}
```

```text
Harry
Hermione
Draco
WizardName { first_name: "Harry" }
WizardName { first_name: "Hermione" }
WizardName { first_name: "Draco" }
```

- `chunk_size` is how many rows the driver reads per round trip.
- The stream holds one connection until it ends or you drop it, and it does not borrow the builder. Inside a [transaction](/guide/transactions/dropped#streams-hold-the-connection), the transaction's other queries wait until the stream ends or is dropped.
- A database error ends the stream: it is yielded, and the next poll returns `None` and gives the connection back. A query that does not compile yields its error as the only item. A row that `stream_as` cannot decode ends the stream the same way: the next poll reads and discards the rest of the result, gives the connection back, and returns `None`. If you drop the stream right after that error instead, the drop cancels the query.
- Dropping a stream before its end cancels the query as the [cancel strategy](/guide/operations/cancellation) says, and with the `tracing` feature [logs it](/guide/operations/logging#streams) as `cancelled`.
