---
title: Official drivers
description: "The drivers that ship with Kiseri, SQLite, Postgres, Turso, libSQL, MySQL, MariaDB, DuckDB, and SQL Server, with Neon on the Postgres one, how they differ, and the database planned next."
---

# Official drivers

Each official driver is a crate that holds a database's dialect and its driver. In `kiseri-sqlite`, `kiseri-postgres`, `kiseri-mysql`, `kiseri-mssql`, and `kiseri-duckdb` the driver is behind the default Cargo feature `driver`, so `default-features = false` leaves the dialect alone (see [compile-only use](/guide/drivers#compile-only-use-without-the-driver)). `kiseri-turso` and `kiseri-libsql` have no such feature: their drivers are the point of the crates, and their dialects come from `kiseri-sqlite`.

## Available

- **[SQLite](/guide/drivers/official/sqlite)**, crate `kiseri-sqlite`. Built on `rusqlite` with bundled SQLite 3.55.0. Open it with `SqliteDriver::open(path)` or `SqliteDriver::in_memory()`.
- **[Postgres](/guide/drivers/official/postgres)**, crate `kiseri-postgres`. Built on `tokio-postgres` with a pool of its own, tested on Postgres 17, 18, and 19. Open it with `PostgresDriver::connect(url)` or `PostgresDriver::builder(url)`.
- **[Neon](/guide/drivers/official/neon)**, in the same crate, `kiseri-postgres`, behind its `neon` feature. Hosted Postgres, on the direct and the pooled endpoint, with TLS built in.
- **[Turso](/guide/drivers/official/turso)**, crate `kiseri-turso`. An embedded database on the `turso` crate, a Rust rewrite of SQLite, with encryption, MVCC, and sync with Turso Cloud. Open it with `TursoDriver::open(path)` or `TursoDriver::in_memory()`.
- **[libSQL](/guide/drivers/official/libsql)**, crate `kiseri-libsql`. A remote `libsql-server` or Turso Cloud database on `libsql`, over HTTP, with a pool of its own. Open it with `LibsqlDriver::connect(url, token)` or `LibsqlDriver::builder(url)`.
- **[MySQL](/guide/drivers/official/mysql)**, crate `kiseri-mysql`. Built on `mysql_async` with a pool of its own, tested on MySQL 8.4 and 9.7, on tokio. Open it with `MysqlDriver::connect(url)` or `MysqlDriver::builder(url)`.
- **[MariaDB](/guide/drivers/official/mariadb)**, in the same crate, `kiseri-mysql`, with a dialect of its own, tested on MariaDB 10.11, 11.4, and 11.8. `kiseri_mysql::connect(url).await` reads the server's flavor and returns the dialect that matches.
- **[DuckDB](/guide/drivers/official/duckdb)**, crate `kiseri-duckdb`. An embedded, analytical database on the `duckdb` crate with a bundled DuckDB 2.0.1, no async runtime, and a build of about three minutes. Open it with `DuckdbDriver::open(path)` or `DuckdbDriver::open_in_memory()`.
- **[SQL Server](/guide/drivers/official/mssql)**, crate `kiseri-mssql`. Built on `tiberius` with a pool of its own, tested on SQL Server 2022 and 2025, on tokio. Its TLS builds a C library. Open it with `MssqlDriver::connect(url)` or `MssqlDriver::builder(url)`.

## How they differ

Every driver runs the same conformance suite, so a query, a transaction, a stream, a cancellation, and a migration behave the same except where this list says otherwise. Each difference is deliberate, and [Building your driver](/guide/drivers/building/testing) shows how the suite records them.

- **Async runtime.** SQLite, Turso, and DuckDB need none: their connection lives on a thread of its own, and any executor works. Postgres runs on the `Runtime` you choose: tokio (the default feature), smol, or your own. libSQL, MySQL, MariaDB, and SQL Server run on tokio only.
- **Connections.** SQLite, Turso, and DuckDB have one, shared by every caller, and wait `acquire_timeout` (5 seconds) before `Error::ConnectionBusy`. DuckDB also opens a file once per process. Postgres has a pool, two per logical CPU by default, and waits `wait_timeout` (5 seconds). libSQL has a pool of 4 and waits `wait_timeout` (5 seconds) too. MySQL and SQL Server have a pool, two per logical CPU by default, and wait `wait_timeout` (5 seconds) as well.
- **TLS.** Postgres takes a connector of your choice through the `tls` feature, or brings one for Neon with the `neon` feature, and libSQL takes one through `with_database`. MySQL and MariaDB have TLS built in behind the `tls` feature of `kiseri-mysql`, and the URL asks for it (`require_ssl=true`). SQL Server has it always on: the URL's `encrypt` and `trust_server_certificate` set it. SQLite, Turso, and DuckDB open a file, so they take none. The Turso sync client brings its own TLS.
- **Transactions.** Postgres, MySQL, and MariaDB apply the isolation level and access mode; SQL Server applies the level and ignores the mode, and rolls its DDL back with the transaction; SQLite, Turso, and libSQL ignore them. MySQL and MariaDB commit a DDL statement at once, so schema changes do not roll back. DuckDB has no isolation levels and no savepoints, so a transaction that asks for either fails before any SQL is sent. A failed statement aborts a DuckDB transaction, and `commit` returns `Error::TransactionAborted`.
- **`insert_id`.** SQLite, Turso, and libSQL report the last inserted row id. DuckDB reports none: use `returning`. MySQL and MariaDB report the first id of a multi-row insert. SQL Server reports none: use `returning`, which it writes as `output`. Postgres does not, so use `returning`; MySQL has none either, and MariaDB has it on insert and delete.
- **A dropped query.** On SQLite, `CancelQuery` and `KillSession` interrupt the statement and `IgnoreQuery` lets it finish. Turso and DuckDB do the same, with DuckDB's `interrupt`. On libSQL, a dropped query discards its connection and the server stops the statement, so `IgnoreQuery` cannot let it finish. Postgres runs `pg_cancel_backend` or `pg_terminate_backend` on a second pooled connection, or sends a cancel request behind a transaction pooler, and MySQL and MariaDB run `KILL QUERY` or `KILL` from a second connection. SQL Server has no `KILL QUERY`, so `CancelQuery` and `KillSession` both run `KILL` on the session from a second connection and close the cancelled connection.
- **`json`, `uuid`, and `jiff` values.** SQLite stores them as text, or a 16-byte blob for a UUID, and parses them on read. Postgres binds and decodes the native column types. MySQL binds JSON and UUIDs as text and decodes `json` and the date and time columns to their `Value` variants. SQL Server binds a UUID as `uniqueidentifier`, stores JSON as text, and decodes the date and time columns to their `Value` variants. A MariaDB `json` column is `longtext`, so it decodes to text. DuckDB binds JSON and UUIDs as text, and reads `json` and `uuid` columns as text that `get` parses; dates and times need `jiff` in both directions.
- **Error codes.** SQLite reports the extended result code, Postgres the SQLSTATE, MySQL, MariaDB, and SQL Server the error number. Turso, libSQL, and DuckDB report none, and the kind of a constraint failure is read from the message.

## Planned

| Release | Database |
| --- | --- |
| v0.9.0 | [ClickHouse](/guide/drivers/official/clickhouse) |
