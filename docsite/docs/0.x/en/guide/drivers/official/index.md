---
title: Official drivers
description: "The drivers that ship with Kiseri, SQLite, Postgres, Turso, libSQL, and MySQL, how they differ, and the databases planned next."
---

# Official drivers

Each official driver is a crate that holds a database's dialect and its driver. In `kiseri-sqlite`, `kiseri-postgres`, and `kiseri-mysql` the driver is behind the default Cargo feature `driver`, so `default-features = false` leaves the dialect alone (see [compile-only use](/guide/drivers#compile-only-use-without-the-driver)). `kiseri-turso` and `kiseri-libsql` have no such feature: their drivers are the point of the crates, and their dialects come from `kiseri-sqlite`.

## Available

- **[SQLite](/guide/drivers/official/sqlite)**, crate `kiseri-sqlite`. Built on `rusqlite` with bundled SQLite 3.55.0. Open it with `SqliteDriver::open(path)` or `SqliteDriver::in_memory()`.
- **[Postgres](/guide/drivers/official/postgres)**, crate `kiseri-postgres`. Built on `tokio-postgres` with a pool of its own, tested on Postgres 17, 18, and 19. Open it with `PostgresDriver::connect(url)` or `PostgresDriver::builder(url)`.
- **[Turso](/guide/drivers/official/turso)**, crate `kiseri-turso`. An embedded database on the `turso` crate, a Rust rewrite of SQLite, with encryption, MVCC, and sync with Turso Cloud. Open it with `TursoDriver::open(path)` or `TursoDriver::in_memory()`.
- **[libSQL](/guide/drivers/official/libsql)**, crate `kiseri-libsql`. A remote `libsql-server` or Turso Cloud database on `libsql`, over HTTP, with a pool of its own. Open it with `LibsqlDriver::connect(url, token)` or `LibsqlDriver::builder(url)`.
- **[MySQL](/guide/drivers/official/mysql)**, crate `kiseri-mysql`, from v0.3.0. Built on `mysql_async` with a pool of its own, tested on MySQL 8.4 and 9.7, on tokio. Open it with `MysqlDriver::connect(url)` or `MysqlDriver::builder(url)`. It refuses a MariaDB server until v0.4.0.

## How they differ

Every driver runs the same conformance suite, so a query, a transaction, a stream, a cancellation, and a migration behave the same except where this list says otherwise. Each difference is deliberate, and [Building your driver](/guide/drivers/building/testing) shows how the suite records them.

- **Async runtime.** SQLite and Turso need none: their connection lives on a thread of its own, and any executor works. Postgres runs on the `Runtime` you choose: tokio (the default feature), smol, or your own. libSQL and MySQL run on tokio only.
- **Connections.** SQLite and Turso have one, shared by every caller, and wait `acquire_timeout` (5 seconds) before `Error::ConnectionBusy`. Postgres has a pool, two per logical CPU by default, and waits `wait_timeout` (5 seconds). libSQL has a pool of 4 and waits `wait_timeout` (5 seconds) too. MySQL has a pool, two per logical CPU by default, and waits `wait_timeout` (5 seconds) as well.
- **TLS.** Postgres takes a connector of your choice through the `tls` feature, and libSQL takes one through `with_database`. MySQL has TLS built in behind its `tls` feature, and the URL asks for it (`require_ssl=true`). SQLite and Turso open a file, so they take none. The Turso sync client brings its own TLS.
- **Transactions.** Postgres and MySQL apply the isolation level and access mode; SQLite, Turso, and libSQL ignore them. MySQL commits a DDL statement at once, so schema changes do not roll back.
- **`insert_id`.** SQLite, Turso, and libSQL report the last inserted row id. MySQL reports the first id of a multi-row insert. Postgres does not, so use `returning`; MySQL has no `returning` either.
- **A dropped query.** On SQLite, `CancelQuery` and `KillSession` interrupt the statement and `IgnoreQuery` lets it finish. Turso does the same. On libSQL, a dropped query discards its connection and the server stops the statement, so `IgnoreQuery` cannot let it finish. Postgres runs `pg_cancel_backend` or `pg_terminate_backend` on a second pooled connection, and MySQL runs `KILL QUERY` or `KILL` from a second connection.
- **`json`, `uuid`, and `jiff` values.** SQLite stores them as text, or a 16-byte blob for a UUID, and parses them on read. Postgres binds and decodes the native column types. MySQL binds JSON and UUIDs as text and decodes `json` and the date and time columns to their `Value` variants.
- **Error codes.** SQLite reports the extended result code, Postgres the SQLSTATE, and MySQL the error number. Turso and libSQL report none, and the kind of a constraint failure is read from the message.

## Planned

| Release | Database |
| --- | --- |
| v0.4.0 | [MariaDB](/guide/drivers/official/mariadb) |
| v0.6.0 | [DuckDB](/guide/drivers/official/duckdb) |
| v0.7.0 | [MSSQL](/guide/drivers/official/mssql) |
| v0.8.0 | [ClickHouse](/guide/drivers/official/clickhouse) |
| v0.9.0 | [Neon](/guide/drivers/official/neon) |
