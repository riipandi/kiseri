---
title: libSQL driver
description: Run Kiseri on a remote libSQL database, a libsql-server or Turso Cloud: the pool, the timeouts, TLS, transactions, migrations, and the limits of a remote database.
---

# libSQL driver

`kiseri-libsql` runs Kiseri on a remote libSQL database: a `libsql-server` (`sqld`) or a database hosted on Turso Cloud. It takes the SQLite compiler and introspector from `kiseri-sqlite` without `rusqlite`, and adds a driver for the `libsql` client. The driver speaks HTTP, keeps a bounded pool of connections of its own, and runs on tokio.

:::warning Ships in v0.2.0
The crate is in the repository and passes the whole driver suite, but it is not on crates.io until v0.2.0. The TLS connector you need for Turso Cloud is yours to bring: see [TLS and Turso Cloud](#tls-and-turso-cloud).
:::

## Install

```toml
[dependencies]
kiseri = "0.1"
kiseri-libsql = "0.2"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

`libsql` panics without a tokio reactor, so every call must run under a tokio runtime. `json`, `uuid`, and `jiff` forward to the features of `kiseri` of the same name, and store the values as `kiseri-sqlite` does. The crate uses `libsql` for remote access only: its embedded and replica modes build a C copy of SQLite that cannot link with the `rusqlite` of `kiseri-sqlite`. For a local file, use [SQLite](/guide/drivers/official/sqlite) or [Turso](/guide/drivers/official/turso).

## Supported versions {#supported-versions}

`kiseri-libsql` depends on `libsql` at the exact version `0.10.0` and is tested against a recent `libsql-server` only. No server version is required or checked. The versions are stated in the [table of supported versions](/guide/limitations#supported-database-versions).

## Connect

```rust
use kiseri::Kiseri;
use kiseri_libsql::{LibsqlDialect, LibsqlDriver};

let driver = LibsqlDriver::connect("http://127.0.0.1:8080", "").await?;
let db = Kiseri::new(LibsqlDialect::new(driver));
let houses = db.select_from("house").select_all().execute().await?;
```

`connect(url, token)` takes the defaults. A token may be empty for a server that checks none. `builder(url)` sets the token and the pool:

```rust
use std::time::Duration;

let driver = LibsqlDriver::builder("http://127.0.0.1:8080")
    .auth_token(std::env::var("TURSO_AUTH_TOKEN")?)
    .max_size(8)
    .wait_timeout(Duration::from_secs(2))
    .request_timeout(Duration::from_secs(10))
    .build()
    .await?;
```

| Setting | What it does |
| --- | --- |
| `auth_token(token)` | The token sent as `Authorization: Bearer` with every request. The builder's `Debug` output leaves it and the URL out, and no error repeats them |
| `max_size(n)` | How many connections the pool opens at most. The default is 4, and 0 is refused |
| `wait_timeout(duration)` | How long a caller waits for a free connection before getting `Error::ConnectionBusy`. The default is 5 seconds |
| `request_timeout(duration)` | How long one request may take, the rows of a read included. The default is 30 seconds, because `libsql` sets none. `Duration::MAX` means no bound |

A request that passes its timeout fails with `Error::Driver` and discards its connection, and the pool keeps working.

## TLS and Turso Cloud

`connect` and the builder open `http://` URLs only. For `https://` or `libsql://` (Turso Cloud), the crate brings no TLS stack, because the one `libsql` 0.10.0 ships is old. Build the `libsql::Database` with a connector you choose and pass it to `LibsqlDriver::with_database`:

```rust
use kiseri_libsql::LibsqlDriver;

let token = std::env::var("TURSO_AUTH_TOKEN")?;
let database = libsql::Builder::new_remote("https://hogwarts-albus.turso.io".to_owned(), token)
    .connector(https_connector)
    .build()
    .await?;
let driver = LibsqlDriver::with_database(database).max_size(8).build().await?;
```

`https_connector` must be a `tower::Service<http::Uri>` for `hyper` 0.14, because that is the version `libsql` 0.10.0 uses. `hyper-rustls` 0.24 is the line that fits. It builds on `rustls` 0.21, so run `cargo audit` on your own tree before you rely on it. Add `libsql = { version = "=0.10.0", default-features = false, features = ["remote"] }` to your dependencies for `libsql::Builder`.

`with_database` returns the same builder, so the pool settings work after it. It is also how a namespace reaches the driver: call `.namespace("name")` on the `libsql::Builder`. `auth_token` on a builder made from a database has no effect, because the database holds its own token.

## Transactions and the network

Every statement is an HTTP request, and a read takes two, so a remote database costs a round trip per call. A transaction holds a stream on the server, and the server ends it when it waits too long:

- A stream that sent no request for 10 seconds expires.
- Another connection that wants the write lock can end a transaction older than 5 seconds.

Both come back as `Error::TransactionAborted` at the next call. Keep a transaction short and do not wait on anything slow inside it. The isolation level and the access mode of a transaction are ignored, as on SQLite.

A pooled connection that has been idle for 9 seconds is reset before use, because the server forgets a stream after 10. A connection whose stream the server dropped is discarded.

## Cancellation

A query whose future or stream is dropped in the middle discards its connection, and the server stops the statement when the connection goes away. `CancelStrategy::IgnoreQuery` cannot let it finish, and `KillSession` is the same as `CancelQuery`. See [Cancellation](/guide/operations/cancellation).

## Migrations

A remote database has a pool of connections, and one of them holds no lock for the others, so the migrator keeps a lock in the database itself. It creates the table `kiseri_migration_lock` with one row. The table has the columns `id`, `locked_at` (the server's time, in seconds, when the lock was last renewed, or 0 when it is free) and `locked_by` (a random id the server makes for each run).

The lock is a lease of 60 seconds:

- A run takes the lock when it is free or when its lease has lapsed, and renews the lease as the first statement of every migration, inside that migration's transaction. The check and the migration commit or roll back together.
- A second migrator on the same database waits. It reads the row, and writes only when the lock is free or lapsed, trying again after a pause that grows from 250 milliseconds to 2 seconds. It gives up with a lock timeout after an hour.
- A run that dies, for example when you press Ctrl-C, leaves the lock behind, and the next run takes it over after 60 seconds. To free it at once, run this statement on the database:

```sql
update kiseri_migration_lock set locked_at = 0;
```

If another run took the lock over while this one was still working, the renewal finds that the lock is no longer yours. The run stops before the next migration with `MigrationError::LockLost`, as the cause of a `MigrationError::Failed` that names the migration that did not run. The migrations the run finished stay recorded, and its release leaves the new owner's lock alone.

There is no heartbeat. The server rolls back a transaction that is older than 5 seconds when another connection writes, even a write that changes no row, so a background renewal would abort every long migration. The cost is that a single migration (or statement) that runs longer than the lease while another migrator waits can be taken over, and the server then rolls it back. Keep each migration under a minute, or run a long one when no other migrator is waiting. The lock table is hidden from introspection.

## Where it differs from SQLite

- **Errors carry no result code.** The server sends only the primary result code, so `DatabaseError::code()` is always `None`, and the `kind()` of a constraint failure is read from the message.
- **A text with a second statement is refused.** The client runs the first statement and drops the rest without an error, so the driver scans the text and fails with `Multiple statements provided`.
- **The client parses SQL before it sends it.** `create temp table`, `vacuum`, and unknown `pragma`s fail, and a connection holds no state of its own, so a `temp` table would not survive anyway.

## Known limits

- The [`kiseri` command](/guide/cli) reaches a libSQL server over `http://` only. Its `libsql://` and `https://` URLs are refused until `libsql` moves to `hyper` 1.
- A local `sqld` with namespaces on reads the namespace from the first label of the host. With `http://127.0.0.1:8080` that label is `127`, which is not a namespace, so use a name such as `http://hogwarts.localhost:8080`.
- `libsql` 0.10.0 pulls `h2` 0.3.27, which has a low-severity advisory (RUSTSEC-2026-0258) that its `hyper` 0.14 line cannot fix. It goes when `libsql` moves to `hyper` 1.
- TLS against Turso Cloud was never run by the project's tests. Only `http://` against a local `libsql-server` is covered.
