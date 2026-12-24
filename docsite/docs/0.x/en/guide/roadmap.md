---
title: Roadmap
description: The order Kiseri is built in, which steps have landed in the repository, and what is planned next.
---

# Roadmap

The order is the order of work, and each step builds on the one before it. Steps 1 to 6 landed in v0.1.0, the first release. Step 7 landed in v0.2.0, step 8 landed in v0.3.0, step 9 landed in v0.4.0, step 10 landed in v0.6.0, step 11 landed in v0.7.0, step 12 landed in v0.8.0, and step 13 landed in v0.9.0.

1. **The query tree and the SQL compilers.** Done in v0.1.0. The tree that every builder produces, and the compilers for SQLite and Postgres (each in its driver crate), tested against a reference set of expected SQL for each dialect. See the [query builder](/guide/query-builder).
2. **Running queries.** Done in v0.1.0. Drivers for SQLite and Postgres, rows and `#[derive(FromRow)]`, transactions with savepoints, streams, and query cancellation. See [running queries](/guide/running-queries), [transactions](/guide/transactions), [drivers](/guide/drivers), [errors](/guide/operations/errors), and [cancellation](/guide/operations/cancellation).
3. **Schema builders and migrations.** Done in v0.1.0. Create, alter, and drop tables and indexes from Rust, read a database's tables and columns, and run migrations from SQL files or from Rust code, in batches with checksums and a lock on Postgres. See [schema builders](/guide/schema) and [migrations](/guide/migrations).
4. **The `kiseri` command.** Done in v0.1.0. Migrations, seeds, databases, and one-off queries from the terminal, configured by `kiseri.toml` and the environment, with Rust migrations and Rust seeds run through your own binary. See [the `kiseri` command](/guide/cli). Not in it: TLS to libSQL.
5. **A wider query surface.** Done in v0.1.0. Joins with several conditions and lateral joins, functions, aggregates, window functions and `case`, set operations, common table expressions, `on_conflict`, JSON paths and helpers, `merge_into` on Postgres, and [plugins](/guide/plugins) (`WithSchema`, `CamelCase`, `ParseJsonResults`, `DeduplicateJoins`). See the [query builder](/guide/query-builder) and [limitations](/guide/limitations).
6. **An optional typed layer.** Done in v0.1.0. `#[derive(Table)]` gives table and column handles that check a filter's value type and a join, `New` and `Patch` structs for inserts and updates, and `kiseri schema:generate` writes the structs from your database. The untyped builder stays complete on its own. See [typed queries](/guide/typed-queries) and [schema commands](/guide/cli/schema).
7. **Turso and libSQL.** Done in v0.2.0. `kiseri-turso` runs an embedded Turso database, with encryption, MVCC, and sync with Turso Cloud. `kiseri-libsql` runs a remote libSQL database over HTTP, with a pool of its own and a migration lock. The `kiseri` command reaches both. See the [Turso driver](/guide/drivers/official/turso), the [libSQL driver](/guide/drivers/official/libsql), and [the `kiseri` command](/guide/cli).
8. **MySQL.** Done in v0.3.0. `kiseri-mysql` runs Kiseri on MySQL 8.4 and newer, on `mysql_async` with a pool of its own and optional TLS, and the migrator takes its lock with `get_lock`. The query builder gains what only MySQL runs: `ignore` and `on_duplicate_key_update` on an insert, `order_by` and `limit` on an update and a delete, `modify_column` and `add_index` on `alter_table`, and `unsigned`. The `kiseri` command reaches MySQL, over TLS too. See the [MySQL driver](/guide/drivers/official/mysql) and [the `kiseri` command](/guide/cli).
9. **MariaDB.** Done in v0.4.0. `MariadbDialect` in `kiseri-mysql` runs Kiseri on MariaDB 10.11 and newer, on the same driver and pool as MySQL, with `returning` on insert and delete and `if not exists` on `create index`. `kiseri_mysql::connect` reads the server's flavor and returns the dialect that matches. The compiler refuses what MariaDB cannot run: lateral joins, the JSON operators `->` and `->>`, `for share`, and `returning` on an update. The `kiseri` command reaches MariaDB, reads the flavor from the server, and now speaks TLS to Postgres. `Context::connect` is async. See the [MariaDB driver](/guide/drivers/official/mariadb) and [the `kiseri` command](/guide/cli).
10. **DuckDB.** Done in v0.6.0. `kiseri-duckdb` runs Kiseri on DuckDB 2.0, an embedded analytical database, on the official `duckdb` crate with a bundled engine, one connection on a thread of its own, and no async runtime. The compiler refuses what DuckDB cannot run: auto-increment and identity columns (a key comes from a sequence), stored generated columns, foreign-key actions that change rows, `insert or abort`, and row locks, and a transaction that asks for a savepoint or an isolation level fails before any SQL. A failed statement aborts a DuckDB transaction, and `commit` returns `TransactionAborted`. The `kiseri` command reaches DuckDB behind an opt-in `duckdb` feature, which release builds leave out. See the [DuckDB driver](/guide/drivers/official/duckdb) and [the `kiseri` command](/guide/cli).
11. **SQL Server.** Done in v0.7.0. `kiseri-mssql` runs Kiseri on SQL Server 2022 and 2025, on `tiberius` with a pool of its own, TLS on `rustls`, and the migrator's lock taken with `sp_getapplock`. `limit` and `offset` keep one API as `offset .. rows fetch next .. rows only`, and `returning` compiles to `output`, so a table with a trigger rejects it. The compiler refuses what T-SQL has no syntax for: `on conflict` and its relatives, row locks, `lateral` joins, and `create table if not exists`. A dropped query stops with `KILL` from a second connection. The `kiseri` command reaches SQL Server by default, and the release builds carry it. See the [SQL Server driver](/guide/drivers/official/mssql) and [the `kiseri` command](/guide/cli).
12. **Neon.** Done in v0.8.0. `kiseri-postgres` runs on Neon's direct and pooled endpoints, and its opt-in `neon` feature brings the TLS connector and recognizes both by their host. The driver has a setting for any Postgres pooler in transaction mode: a dropped query ends alone, a query recovers after a schema change, and the migrator refuses the pooler and asks for a direct connection. See [Neon](/guide/drivers/official/neon) and [Behind a transaction pooler](/guide/drivers/official/postgres#transaction-pooler).
13. **ClickHouse.** Done in v0.9.0. `kiseri-clickhouse` runs Kiseri on ClickHouse 26.3 and 26.8, on the official `clickhouse` client over HTTP. `update` compiles to `alter table .. update`, an `insert` sends its rows as data in any number, and the driver sends the settings that keep a null a null. ClickHouse has no transactions, so starting one is an error, and the migrator's lock is a table. The compiler refuses what ClickHouse has no syntax for: `returning`, the upsert forms, unique constraints, and foreign keys. The `kiseri` command reaches ClickHouse by default. See the [ClickHouse driver](/guide/drivers/official/clickhouse).

## Database support

v0.1.0 shipped SQLite and Postgres, v0.2.0 added Turso and libSQL, v0.3.0 added MySQL, v0.4.0 added MariaDB, v0.6.0 added DuckDB, v0.7.0 added SQL Server, v0.8.0 added Neon, and v0.9.0 added ClickHouse. No other database is scheduled.

| Release | Databases |
| --- | --- |
| v0.2.0 | Turso, libSQL |
| v0.3.0 | MySQL |
| v0.4.0 | MariaDB |
| v0.6.0 | DuckDB |
| v0.7.0 | SQL Server |
| v0.8.0 | Neon |
| v0.9.0 | ClickHouse |

v0.5.0 adds no database. MySQL and MariaDB share one crate, `kiseri-mysql`.

## Not scheduled yet {#not-scheduled-yet}

These have no release target. Each waits on a decision, and none is promised for a given release.

- **Views, schemas, custom types, and comments in the schema builders.** The builders cover tables and indexes. Until they grow, run that SQL as a [raw statement](/guide/query-builder/raw-sql#run-a-statement), or write it in a [SQL migration](/guide/migrations/sql) file, which sends each statement as written.
- **TLS to libSQL in the `kiseri` command.** The library's `tls` feature works for Postgres ([Postgres driver](/guide/drivers/official/postgres#tls)), and so does a TLS connector for libSQL ([libSQL driver](/guide/drivers/official/libsql#tls-and-turso-cloud)). The command refuses `libsql://` and `https://` URLs, because the TLS connector that fits `libsql` brings known security advisories. It waits until `libsql` moves to `hyper` 1. Against a remote server, use an SSH tunnel or a private network.
- **More Postgres value types.** `numeric` comes back as text today. Arrays, `interval`, and `inet` fail to decode: cast the column to `text` in the query, or leave it out. See [Decoding values](/guide/drivers/official/postgres#decoding-values).

Follow progress in the [repository](https://github.com/riipandi/kiseri) and the [release notes](/releases).
