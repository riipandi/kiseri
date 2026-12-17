---
title: Official drivers
description: "The drivers that ship with Kiseri, SQLite and Postgres, how they differ, and the databases planned next."
---

# Official drivers

Each official driver is a crate that holds a database's dialect and its driver. The driver is behind the default Cargo feature `driver`, so `default-features = false` leaves the dialect alone (see [compile-only use](/guide/drivers#compile-only-use-without-the-driver)).

## Available

- **[SQLite](/guide/drivers/official/sqlite)**, crate `kiseri-sqlite`. Built on `rusqlite` with bundled SQLite 3.55.0. Open it with `SqliteDriver::open(path)` or `SqliteDriver::in_memory()`.
- **[Postgres](/guide/drivers/official/postgres)**, crate `kiseri-postgres`. Built on `tokio-postgres` with a pool of its own, tested on Postgres 17, 18, and 19. Open it with `PostgresDriver::connect(url)` or `PostgresDriver::builder(url)`.

## How they differ

Both drivers run the same conformance suite, so a query, a transaction, a stream, a cancellation, and a migration behave the same except where this list says otherwise. Each difference is deliberate, and [Building your driver](/guide/drivers/building/testing) shows how the suite records them.

- **Async runtime.** SQLite needs none: its connection lives on a thread of its own, and any executor works. Postgres runs on the `Runtime` you choose: tokio (the default feature), smol, or your own.
- **Connections.** SQLite has one, shared by every caller, and waits `acquire_timeout` (5 seconds) before `Error::ConnectionBusy`. Postgres has a pool, two per logical CPU by default, and waits `wait_timeout` (5 seconds).
- **TLS.** Postgres takes a connector of your choice through the `tls` feature. SQLite opens a file, so it has none.
- **Transactions.** Postgres applies the isolation level and access mode; SQLite ignores them.
- **`insert_id`.** SQLite reports the last inserted row id. Postgres does not, so use `returning`.
- **A dropped query.** On SQLite, `CancelQuery` and `KillSession` interrupt the statement and `IgnoreQuery` lets it finish. Postgres runs `pg_cancel_backend` or `pg_terminate_backend` on a second pooled connection.
- **`json`, `uuid`, and `jiff` values.** SQLite stores them as text, or a 16-byte blob for a UUID, and parses them on read. Postgres binds and decodes the native column types.
- **Error codes.** SQLite reports the extended result code, Postgres the SQLSTATE.

## Planned

| Release | Database |
| --- | --- |
| v0.2.0 | [Turso](/guide/drivers/official/turso), [libSQL](/guide/drivers/official/libsql) |
| v0.3.0 | [MySQL](/guide/drivers/official/mysql), [MariaDB](/guide/drivers/official/mariadb) |
| v0.4.0 | [DuckDB](/guide/drivers/official/duckdb) |
| v0.5.0 | [MSSQL](/guide/drivers/official/mssql) |
| v0.6.0 | [ClickHouse](/guide/drivers/official/clickhouse) |
| v0.7.0 | [Neon](/guide/drivers/official/neon) |
