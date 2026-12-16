---
title: Logging queries
description: Log every query that runs as a tracing event, with its SQL, duration, row count, and outcome, and turn on parameter values only when you need them.
---

# Logging queries

:::warning Unreleased
Query logging works in the repository. Nothing is released yet, and names can change before v0.1.0. See [Installation](/guide/installation#try-the-library).
:::

Kiseri can write one [`tracing`](https://docs.rs/tracing) event for each query it runs. The feature is off by default: a build without it has no `tracing` dependency and no logging code.

## Turn it on

Enable the `tracing` feature on `kiseri` (a local checkout, see [Installation](/guide/installation)), and add a subscriber of your choice. This one uses `tracing-subscriber`:

```toml
[dependencies]
kiseri = { path = "../kiseri/crates/kiseri", features = ["tracing"] }
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
```

The driver crates need no feature: the events come from `kiseri` itself, so they look the same on SQLite and Postgres.

The events use the target `kiseri::query`. A success is logged at `DEBUG` and a failure at `ERROR`, so a filter on the target and the level picks what you see. The snippets on this page run inside an `async fn` that returns `kiseri::Result<()>`, against the `house` table from [Running queries](/guide/running-queries#a-schema-to-run-against):

```rust
use kiseri::Kiseri;
use kiseri_sqlite::{SqliteDialect, SqliteDriver};
use tracing_subscriber::EnvFilter;

// No timestamps or colors, so the output below is easy to read.
tracing_subscriber::fmt()
    .with_env_filter(EnvFilter::new("kiseri::query=debug"))
    .with_ansi(false)
    .without_time()
    .init();

let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory()?));

db.insert_into("house")
    .values([("name", "Gryffindor".into())])
    .execute()
    .await?;
db.select_from("house")
    .select(["name"])
    .and_where("name", "=", "Gryffindor")
    .execute()
    .await?;

// The same name twice breaks the unique constraint, which logs at ERROR.
let again = db
    .insert_into("house")
    .values([("name", "Gryffindor".into())])
    .execute()
    .await;
assert!(again.is_err());
```

It prints one line per query:

```text
DEBUG kiseri::query: sql="insert into \"house\" (\"name\") values (?)" duration_ms=0.107959 rows=0 affected_rows=1 query_id=2 outcome="ok"
DEBUG kiseri::query: sql="select \"name\" from \"house\" where \"name\" = ?" duration_ms=0.141666 rows=1 query_id=3 outcome="ok"
ERROR kiseri::query: sql="insert into \"house\" (\"name\") values (?)" duration_ms=0.057334 rows=0 query_id=4 outcome="unique_violation"
```

## What an event holds

| Field | Holds |
| --- | --- |
| `sql` | The SQL text, with its placeholders. Values are not in it |
| `duration_ms` | How long the driver took to run the query, in milliseconds. It does not include the wait for a connection |
| `rows` | The number of rows the query returned |
| `affected_rows` | The number of rows a write changed, or no field when the driver cannot say |
| `query_id` | A number that identifies the query in this process |
| `outcome` | `ok`, or the kind of the error (see below) |
| `parameters` | The bound values, only when you ask for them (see below) |

`outcome` is one of `ok`, `unique_violation`, `foreign_key_violation`, `not_null_violation`, `check_violation`, `database_error` (any other error the database reports), `cancelled` (the database cancelled the query, or you dropped a [stream](/guide/running-queries/streams) before its end), `connection_busy`, `transaction_aborted`, `transaction_committed`, `driver_error`, or `error` (anything else, such as a row that fails to decode). A query that does not compile never reaches the database, so it has no event. They match the variants of [`Error`](/guide/operations/errors).

The error message is never logged. A database can repeat the values of a failed statement in its message, and the message is the one place those values would leak into a log you did not mean to fill with them.

## Streams

A [stream](/guide/running-queries/streams) emits one event, when it ends or fails, with the rows of the whole read. Its duration includes the time your code spends between chunks.

A stream you drop before its end emits one event too, with `outcome="cancelled"` at `DEBUG` (you chose to stop, so nothing failed), the rows the driver had given up until then, and the time until the drop. This reads one chunk of two rows from a table of three and drops the stream (`StreamExt` is from `futures-util`, as on the [streams page](/guide/running-queries/streams)):

```rust
use futures_util::StreamExt;

let mut rows = db.select_from("wizard").select(["first_name"]).order_by("id").stream(2);
let first = rows.next().await;
drop(rows);
```

```text
DEBUG kiseri::query: sql="select \"first_name\" from \"wizard\" order by \"id\"" duration_ms=0.156375 rows=2 query_id=3 outcome="cancelled"
```

`rows` counts whole chunks, since the driver gives up a chunk at a time: dropping this stream after its first row still reports two. A stream that already failed reports its error, even if you drop it before taking the error.

## Parameter values

Bound values can hold personal data, so they stay out of the log unless you ask. `log_parameters(true)` returns an instance that adds a `parameters` field, written as the `Debug` form of the list:

```rust
let db = db.log_parameters(true);

db.select_from("house")
    .select(["name"])
    .and_where("name", "=", "Gryffindor")
    .execute()
    .await?;
```

```text
DEBUG kiseri::query: sql="select \"name\" from \"house\" where \"name\" = ?" duration_ms=0.042709 rows=1 query_id=5 outcome="ok" parameters="[Text(\"Gryffindor\")]"
```

The setting belongs to the instance it was set on and to what you make from it: its builders, transactions, and streams. A clone you made before keeps the old setting.

## What is not logged

- `begin`, `commit`, and `rollback` of a [transaction](/guide/transactions). A savepoint command runs as a query, so it is logged.
- A failure to get a connection, such as `ConnectionBusy`. The event needs a query that ran.
- A stream you drop before its first poll, because it has not started a query yet.
- A query that you cancel by dropping its future. See [Cancellation](/guide/operations/cancellation).
