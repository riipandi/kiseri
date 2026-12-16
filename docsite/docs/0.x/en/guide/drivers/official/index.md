---
title: Official drivers
description: "The drivers that ship with Kiseri, SQLite and Postgres, side by side: connections, runtime, TLS, cancellation, and how values are stored."
---

# Official drivers

Each official driver is a crate that holds a database's dialect and its driver. The driver is behind the default Cargo feature `driver`, so `default-features = false` leaves the dialect alone (see [compile-only use](/guide/drivers#compile-only-use-without-the-driver)). The table sets the two working drivers side by side; each has its own page.

| | [SQLite](/guide/drivers/official/sqlite) | [Postgres](/guide/drivers/official/postgres) |
| --- | --- | --- |
| Crate | `kiseri-sqlite` | `kiseri-postgres` |
| Built on | `rusqlite`, with bundled SQLite | `tokio-postgres`, with a pool of its own |
| Status | Works | Works |
| Database version | Bundled SQLite 3.55.0, the only one tested ([details](/guide/drivers/official/sqlite#supported-versions)) | Postgres 17 or newer, tested on 17, 18, and 19 ([details](/guide/drivers/official/postgres#supported-versions)) |
| Open it with | `SqliteDriver::open(path)` or `SqliteDriver::in_memory()` | `PostgresDriver::connect(url)` or `PostgresDriver::builder(url)` |
| Async runtime | None needed: the connection lives on a thread of its own, and any executor works | You choose a `Runtime`: tokio (the default feature), smol, or your own |
| Connections | One, shared by every caller | A pool, four per CPU by default |
| When it is busy | `acquire_timeout`, 5 seconds by default, then `Error::ConnectionBusy` | `wait_timeout`, 5 seconds by default, then `Error::ConnectionBusy` |
| TLS | Not applicable: it opens a file | The `tls` feature and a connector of your choice |
| Isolation level and access mode | Ignored | Applied to the transaction |
| `insert_id` of a write | The last inserted row id | Not reported: use `returning` |
| Dropped query | `CancelQuery` and `KillSession` interrupt the statement; `IgnoreQuery` lets it finish | `pg_cancel_backend` or `pg_terminate_backend` on a second pooled connection |
| `json`, `uuid`, `jiff` values | Stored as text, or a 16-byte blob for a UUID, and parsed when you read them | Bound to and decoded from the native column types |
| Error code | The extended result code | The SQLSTATE |

Both drivers run the same conformance suite, so a query, a transaction, a stream, a cancellation, and a migration behave the same wherever the table does not name a difference. Each difference in it is a deliberate one, and [Building your driver](/guide/drivers/building/testing) shows how the suite records them.

Turso and libSQL are [planned for v0.2.0](/guide/drivers/official/turso).
