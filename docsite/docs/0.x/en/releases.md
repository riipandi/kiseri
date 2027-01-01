---
title: Release notes
description: What changed in each Kiseri release, newest first, and what is waiting for the next one.
sidebar: false
---

# Release notes

What changed in each release, newest first, grouped by area.

There is no backward compatibility before 1.0. A release that changes the API raises the minor number, a fix raises the patch number, and a breaking change starts with **Breaking**. One page covers every crate; they share one version.

## Unreleased

## v0.11.0

_Jan 1, 2027_

Kiseri now warns when you build a SELECT query and discard it without using it. The Turso driver also keeps a wake notification that could previously be lost while waiting for the engine.

**Highlights**

- Catch a discarded SELECT at compile time: [Query builder](/guide/query-builder).
- Keep Turso's worker from losing a wake notification while it waits: [Turso driver](/guide/drivers/official/turso).

**Query builder**

- Breaking: warn (`unused_must_use`) when a select is built and dropped without being run or compiled. A crate that denies warnings stops compiling at that line: call `execute()` or `compile()`, or write `let _ =` to drop the query on purpose. The SQL does not change. ([#113](https://github.com/riipandi/kiseri/pull/113))

**Turso**

- Fix a wait in the Turso driver's worker thread that could miss its wake and never end. No statement was seen to hang; the same wait did hang the project's sync tests. ([#114](https://github.com/riipandi/kiseri/pull/114))

## v0.10.0

_Dec 29, 2026_

Kiseri refuses stacked MySQL and MariaDB statements, keeps migration folders inside the crate and the project, and writes schema check values into the SQL. Upgrade if you build JSON paths by hand, roll back a remote database, or send more than one control statement to MySQL or MariaDB.

**Highlights**

- Refuse a second statement in caller SQL that MySQL or MariaDB takes as text: [MySQL driver](/guide/drivers/official/mysql).
- Ask before `migration:rollback` on a remote database, unless you pass `--force`: [Migration commands](/guide/cli/migrations#migrationrollback).
- Keep `migrations!` and `seeds!` folders inside the crate: [Rust migrations](/guide/migrations/rust#embed-a-folder-with-migrations).
- Write `check` and `generated_always_as` values into the SQL: [Tables](/guide/schema/tables).
- Refuse a JSON array location that is not an integer or `#-` plus digits: [Expressions, functions, and JSON](/guide/query-builder/expressions).

**Query builder**

- Breaking: refuse a JSON array location that is not an integer or `#-` plus digits. A hand-built node with other text now fails `compile()` with `Error::InvalidJsonArrayLocation`. ([#111](https://github.com/riipandi/kiseri/pull/111))

**Schema and migrations**

- Breaking: `check`, `generated_always_as`, `add_check_constraint`, `modify_front`, and `modify_end` write values into the SQL. A list of values in those clauses is refused. ([#111](https://github.com/riipandi/kiseri/pull/111))
- Breaking: `migrations!` and `seeds!` refuse a folder that leaves the crate, and refuse a symlink folder or file. Move the files into the crate. ([#111](https://github.com/riipandi/kiseri/pull/111))
- Refuse a symlink folder or file in `read_sql_dir`. ([#111](https://github.com/riipandi/kiseri/pull/111))

**CLI**

- Breaking: `migration:rollback` asks for the database name when the database is not local, unless you pass `--force`. ([#111](https://github.com/riipandi/kiseri/pull/111))
- Breaking: `[migrations] dir` and `[seeds] dir` must stay inside the project folder, and a symlink is refused. ([#111](https://github.com/riipandi/kiseri/pull/111))
- Fix a MySQL or MariaDB URL parameter error so it names the parameter and omits the value. ([#111](https://github.com/riipandi/kiseri/pull/111))
- Fix an unsupported `sslmode` error so it names the allowed modes and omits the rejected value. ([#111](https://github.com/riipandi/kiseri/pull/111))
- Hide a `password=` value after `#` in a printed URL. ([#111](https://github.com/riipandi/kiseri/pull/111))

**Drivers**

- Breaking: refuse a second statement in caller SQL that MySQL or MariaDB takes as text, such as `rollback; drop table ...`. Send one control statement. ([#111](https://github.com/riipandi/kiseri/pull/111))

## v0.9.1

_Dec 29, 2026_

Kiseri builds on current releases of its dependencies. No API and no generated SQL changed, so moving from v0.9.0 needs no change in your code.

**General**

- Change the minimum versions of the dependencies: `tokio` 1.55.0, `async-io` 2.7.0, `uuid` 1.30.0, `thiserror` 2.0.24, and `tracing` 0.1.45. The minimum Rust version stays at 1.90. ([#109](https://github.com/riipandi/kiseri/pull/109))

## v0.9.0

_Dec 24, 2026_

Kiseri runs on ClickHouse, with a dialect, a driver over HTTP, and the `kiseri` command. Nothing else needs a change in your code.

**Highlights**

- Connect with `ClickhouseDriver::connect(url)` and use the same query builder: [ClickHouse driver](/guide/drivers/official/clickhouse).
- Insert any number of rows in one statement: [Insert many rows](/guide/drivers/official/clickhouse#inserts).
- Run migrations and seeds on ClickHouse from the release binary: [The `kiseri` command](/guide/cli).
- Learn at compile time what ClickHouse cannot run, such as `returning` and foreign keys: [What ClickHouse cannot run](/guide/drivers/official/clickhouse#limits).
- Write a dialect for a database without transactions or sessions: [Write a dialect](/guide/drivers/building/dialect).

**Drivers**

- Add `kiseri-clickhouse`, which runs Kiseri on ClickHouse 26.3 and 26.8 over HTTP: `ClickhouseDialect` and `ClickhouseDriver`. An `update` compiles to `alter table .. update`, an `insert` sends any number of rows as data, and a dropped query is stopped on the server. ClickHouse has no transactions, so starting one is an error: [ClickHouse driver](/guide/drivers/official/clickhouse). ([#100](https://github.com/riipandi/kiseri/pull/100))
- Add hooks to `DefaultQueryCompiler` for a dialect of your own, each off by default: `get_typed_parameter_placeholder`, `update_as_alter_table`, `write_where_true`, `rename_table_statement`, `set_operations_write_distinct`, and `wrap_ordered_set_operations`. `Clause` gains `Unique`, `ForeignKey`, `NamedPrimaryKey`, and `TemporaryTable` to refuse: [Write a dialect](/guide/drivers/building/dialect). ([#100](https://github.com/riipandi/kiseri/pull/100))

**Queries**

- Change `Vec<u8>` to read a text column too, as its UTF-8 bytes; it failed with `Error::Decode` before: [What a column converts to](/guide/running-queries/rows#what-a-column-converts-to). ([#100](https://github.com/riipandi/kiseri/pull/100))

**Migrations**

- Add `DialectAdapter::supports_transactions`, `true` by default. Where it is `false` (ClickHouse), a `Seed` runs without a transaction, and one that fails keeps the rows it already wrote. Add `DialectAdapter::migration_lock_needs_session`, `true` by default, for a lock that lives outside a session. ([#100](https://github.com/riipandi/kiseri/pull/100))

**CLI**

- Connect to ClickHouse with `clickhouse://` and `clickhouses://` URLs, in the release binary too: [Configuration](/guide/cli/configuration). ([#100](https://github.com/riipandi/kiseri/pull/100))

## v0.8.0

_Dec 23, 2026_

Kiseri runs on Neon, and the Postgres driver is safe behind a pooler in transaction mode. Nothing breaks: the `neon` feature is off by default, and `Driver::keeps_session` has a default.

**Highlights**

- Connect to Neon's direct and pooled endpoints with the `neon` feature of `kiseri-postgres`, which brings verified TLS: [Neon](/guide/drivers/official/neon).
- Fix dropped queries that cancelled another client's query behind PgBouncer: set `transaction_pooler(true)` for a pooler in transaction mode: [Behind a transaction pooler](/guide/drivers/official/postgres#transaction-pooler).

<details>
<summary>All changes (8)</summary>

**Postgres**

- Add `PostgresDriverBuilder::transaction_pooler`, for a server that is a pooler in transaction mode. A dropped query is then cancelled through the pooler, which reaches no other client's query: [Behind a transaction pooler](/guide/drivers/official/postgres#transaction-pooler). ([#97](https://github.com/riipandi/kiseri/pull/97))
- Recover a query that a schema change broke behind such a pooler, where it kept failing with SQLSTATE `0A000`. ([#97](https://github.com/riipandi/kiseri/pull/97))
- Add the `neon` feature, off by default. A host under `neon.tech` gets TLS with a checked certificate, and a pooled one gets the pooler setting: [Neon](/guide/drivers/official/neon). ([#97](https://github.com/riipandi/kiseri/pull/97))

**Migrations**

- Refuse to migrate through a transaction pooler with `MigrationError::NoSession`, because the lock did not keep a second migrator out and could stay behind. `status` still runs. ([#97](https://github.com/riipandi/kiseri/pull/97))
- Add `Driver::keeps_session`, `true` by default, for a driver to say that its connections share sessions: [The driver contracts](/guide/drivers/building/driver). ([#97](https://github.com/riipandi/kiseri/pull/97))

**CLI**

- Refuse a pooled Neon URL in `migration:run`, `migration:rollback`, `migration:reset`, `migration:fresh`, and `database:reset`, before anything is dropped. ([#97](https://github.com/riipandi/kiseri/pull/97))
- Add `transaction_pooler` to `kiseri.toml`, for a pooler other than Neon's: [Behind a transaction pooler](/guide/cli/configuration#transaction-pooler). ([#97](https://github.com/riipandi/kiseri/pull/97))
- Use TLS for a host under `neon.tech` even with `sslmode=disable`: [Postgres over TLS](/guide/cli/configuration#postgres-over-tls). ([#97](https://github.com/riipandi/kiseri/pull/97))

</details>

## v0.7.0

_Dec 22, 2026_

Kiseri runs on SQL Server 2022 and 2025 through a new crate, `kiseri-mssql`, and the `kiseri` command reaches SQL Server by default. Nothing breaks: `Clause` and `SavepointCommand` are non-exhaustive, and the new compiler hooks and adapter methods have defaults that keep today's SQL.

**Highlights**

- Run queries, transactions, migrations, and the schema introspector on SQL Server, over TLS, with a pool of connections: [SQL Server driver](/guide/drivers/official/mssql).
- Keep `limit`, `offset`, and `returning` as they are: the compiler writes `offset .. rows fetch next .. rows only` and `output inserted.<column>`, and refuses what T-SQL has no syntax for, such as `on conflict`, row locks, and `create table if not exists`, before any SQL is sent: [Pagination](/guide/drivers/official/mssql#pagination) and [What SQL Server cannot run](/guide/drivers/official/mssql#limits).
- Point the `kiseri` command at a server with a `mssql://` URL. The release archives and the Docker image carry SQL Server: [The database URL](/guide/cli/configuration#the-database-url).
- Fix a panic when a program links both `kiseri-mysql` with `tls` and `kiseri-mssql`: the MySQL driver now installs `ring` as the process-wide `rustls` provider when none is installed: [MySQL TLS](/guide/drivers/official/mysql#tls).

<details>
<summary>All changes (14)</summary>

**General**

- Add `DefaultQueryCompiler` hooks for T-SQL, each a no-op by default: `paginate_with_offset_fetch`, `returning_as_output`, `recursive_keyword`, `get_delete_using_keyword`, `get_merge_terminator`, `get_column_data_type`, `get_add_column_keyword`, `add_columns_share_keyword`, and `get_alter_column_type_keyword`: [Writing a dialect](/guide/drivers/building/dialect). ([#89](https://github.com/riipandi/kiseri/pull/89))
- Add `DialectAdapter::supports_create_if_not_exists` and `savepoint_statements`, with `SavepointCommand` and `Clause::CreateTableIfNotExists`. A database without `create table if not exists` makes the migrator look for its table first, and a database with another savepoint syntax says it per command. ([#89](https://github.com/riipandi/kiseri/pull/89))
- Accept `nvarchar(n)`, `nvarchar(max)`, `varchar(max)`, `bit`, `uniqueidentifier`, `datetime2`, and `datetimeoffset` as column data types. ([#89](https://github.com/riipandi/kiseri/pull/89))

**SQL Server**

- Add `kiseri-mssql`, which runs Kiseri on SQL Server 2022 and 2025 with `MssqlDriver::connect` and `builder` (`max_size`, `wait_timeout`), on `tiberius` with TLS from `rustls`: [SQL Server driver](/guide/drivers/official/mssql). The TLS library builds C code, so the build needs a C compiler. ([#89](https://github.com/riipandi/kiseri/pull/89))
- Read a `mssql://` URL or an ADO string, require encryption unless the URL says `encrypt=false`, and accept a self-signed certificate only with `trust_server_certificate=true`: [TLS](/guide/drivers/official/mssql#tls). An unknown URL parameter is refused, and no error, `Debug`, or log carries the password. ([#89](https://github.com/riipandi/kiseri/pull/89))
- Write `limit` and `offset` as `offset .. rows fetch next .. rows only`, with an `order by` added when the query has none, and `returning` as `output inserted.` or `deleted.`: [Pagination](/guide/drivers/official/mssql#pagination) and [`returning` is `output`](/guide/drivers/official/mssql#output). A table with an enabled trigger rejects `output`. ([#89](https://github.com/riipandi/kiseri/pull/89))
- Quote identifiers in `[` and `]`, number parameters `@P1`, `@P2`, write `N'..'` text and `1` and `0` booleans, and map `boolean`, `uuid`, `text`, `json`, `timestamp`, and `timestamptz` to SQL Server's column types. ([#89](https://github.com/riipandi/kiseri/pull/89))
- Refuse what SQL Server cannot run before any SQL: `on conflict` and its relatives, row locks, `materialized`, `lateral`, `filter (where ..)`, `distinct on`, `intersect all`, `except all`, identity and stored generated columns, and `if not exists` on `create table` and `create index`: [What SQL Server cannot run](/guide/drivers/official/mssql#limits). ([#89](https://github.com/riipandi/kiseri/pull/89))
- Send an explicit isolation level on every transaction and put it back afterwards, write savepoints as `save transaction` and save again after a rollback, and close a connection whose transaction the server ended: [Transactions](/guide/drivers/official/mssql#transactions). ([#89](https://github.com/riipandi/kiseri/pull/89))
- Stop a dropped query with `KILL <session id>` from a second connection, which needs `ALTER ANY CONNECTION`: [Cancellation](/guide/operations/cancellation#sql-server). ([#89](https://github.com/riipandi/kiseri/pull/89))
- Tell the failures apart by error number (2627 and 2601 are `UniqueViolation`, 515 `NotNullViolation`, 547 a `ForeignKeyViolation` or a `CheckViolation`), with the key value of a duplicate left out of the text: [Errors](/guide/drivers/official/mssql#errors). ([#89](https://github.com/riipandi/kiseri/pull/89))
- Run the migrator with a `sp_getapplock` session lock and a table created without `if not exists`: [Migrations](/guide/drivers/official/mssql#migrations). ([#89](https://github.com/riipandi/kiseri/pull/89))

**MySQL**

- Install `ring` as the process-wide `rustls` provider when a URL asks for TLS and none is installed, so a program that links `kiseri-mysql` with `tls` and `kiseri-mssql` (which brings `aws-lc-rs`) no longer panics on its first TLS connection. ([#89](https://github.com/riipandi/kiseri/pull/89))

**CLI**

- Add the `mssql` feature of `kiseri-cli`, on by default, and `mssql://` URLs. `database:create`, `database:drop`, `database:reset`, `migration:fresh`, and `schema:generate` run on SQL Server, `database:drop` ends the other sessions first, and a non-local host asks for confirmation: [Databases](/guide/cli/database). ([#89](https://github.com/riipandi/kiseri/pull/89))

</details>

## v0.6.0

_Dec 22, 2026_

Kiseri runs on DuckDB through a new crate, `kiseri-duckdb`, and the `kiseri` command reaches DuckDB behind an opt-in feature. Nothing breaks: `Clause` is non-exhaustive, and the new adapter methods have defaults.

**Highlights**

- Run queries, migrations, and the schema introspector on DuckDB 2.0, embedded in your process: [DuckDB driver](/guide/drivers/official/duckdb).
- Get a clear `UnsupportedClause` error before any SQL is sent when you use something DuckDB cannot run, such as savepoints, auto-increment columns, or `cascade`: [What DuckDB cannot run](/guide/drivers/official/duckdb#limits).
- Point the `kiseri` command at a DuckDB file with `duckdb:<path>`, after `cargo install kiseri-cli --features duckdb`: [The database URL](/guide/cli/configuration#the-database-url).

<details>
<summary>All changes (11)</summary>

**General**

- Add `Clause` variants for what a database can refuse (`InsertOrAbortFailRollback`, `AutoIncrement`, `Identity`, `StoredGeneratedColumn`, `ForeignKeyAction`, `Savepoint`, `IsolationLevel`), so an unsupported clause is an `Error::UnsupportedClause` at `compile()` or `execute`. ([#86](https://github.com/riipandi/kiseri/pull/86))
- Add `DialectAdapter::supports_savepoints` and `supports_isolation_levels` (both `true` by default). A database that returns `false` makes `savepoint`, `rollback_to_savepoint`, `release_savepoint`, and an isolation level fail with `Error::UnsupportedClause` before any SQL is sent: [Transactions](/guide/transactions/manual). ([#86](https://github.com/riipandi/kiseri/pull/86))
- Add the `DefaultQueryCompiler` hook `parenthesize_json_reference`, for a dialect that needs parentheses around a JSON reference such as `(data->>'house')`; it is `false` by default. ([#86](https://github.com/riipandi/kiseri/pull/86))

**DuckDB**

- Add `kiseri-duckdb`, which runs Kiseri on DuckDB 2.0 with `DuckdbDriver::open`, `open_in_memory`, and `builder` (`read_only`, `threads`, `max_memory`, `acquire_timeout`), on the bundled `duckdb` crate: [DuckDB driver](/guide/drivers/official/duckdb). ([#86](https://github.com/riipandi/kiseri/pull/86))
- Run each database on one connection held by a worker thread, so a file opens once per process: a second open of the same file fails with `Error::Driver`, and `:memory:` is private to its driver. Reads run as a stream, and a dropped query is interrupted. ([#86](https://github.com/riipandi/kiseri/pull/86))
- Support `returning` on an insert, an update, and a delete, `on conflict`, transactional DDL, and the schema introspector. `insert_id` is always `None`, so read a key from `returning`. ([#86](https://github.com/riipandi/kiseri/pull/86))
- Refuse what DuckDB cannot run before any SQL: `insert or abort`, `or fail`, and `or rollback`, row locks, savepoints, isolation levels, auto-increment and `generated .. as identity` columns, `stored` generated columns, and `cascade`, `set null`, and `set default` on a foreign key. Take a key from `create sequence` and `nextval`: [What DuckDB cannot run](/guide/drivers/official/duckdb#limits). ([#86](https://github.com/riipandi/kiseri/pull/86))
- Tell the failures apart by kind (`UniqueViolation`, `ForeignKeyViolation`, `NotNullViolation`, and the rest), read from the message because DuckDB has no codes, with the key value of a duplicate or foreign key left out of the text. A failed statement aborts the open transaction, so `commit` returns `Error::TransactionAborted` and only `rollback` works: [Errors](/guide/drivers/official/duckdb#errors). ([#86](https://github.com/riipandi/kiseri/pull/86))
- Turn off extension autoinstall and autoload, build without ICU, and refuse more than one statement in a raw text, with one limit: a text holding a `$tag$` quote lets a `;` through: [Guards](/guide/drivers/official/duckdb#guards). ([#86](https://github.com/riipandi/kiseri/pull/86))

**CLI**

- Add the `duckdb` feature of `kiseri-cli`, off by default, and `duckdb:<path>`, `duckdb://<path>`, and `duckdb::memory:` URLs. The release archives and the Docker image leave it out because DuckDB adds about 47 MB and minutes to the build: install it with `cargo install kiseri-cli --features duckdb`: [The `kiseri` command](/guide/cli/configuration#the-database-url). ([#86](https://github.com/riipandi/kiseri/pull/86))
- Run `database:create`, `database:drop`, `database:reset`, `migration:fresh`, and `schema:generate` on DuckDB. `database:drop` removes the file and its `.wal` after it reads the `DUCK` magic, and leaves the `<file>.tmp` spill folder. `migration:fresh` drops views, tables, and sequences, and `schema:generate` writes every DuckDB column as `kiseri::Value`: [Databases](/guide/cli/database). ([#86](https://github.com/riipandi/kiseri/pull/86))

</details>

## v0.5.0

_Dec 21, 2026_

The query builder gains `explain`, `modify_end`, and multi-table updates and deletes for MySQL and MariaDB, and the `kiseri` command can verify a server signed by a private authority. One change breaks code that builds query nodes with struct literals.

**Highlights**

- Ask the database for a query's plan with `explain`, on select, insert, update, and delete: [Explain a query](/guide/query-builder/raw-sql#explain-and-modify-end).
- Update or delete across several tables in one statement on MySQL and MariaDB: [Several tables in one statement](/guide/query-builder/writes#multi-table).
- Point the `kiseri` command at a server with a private CA through `sslrootcert`, and use `sslmode=verify-ca` on Postgres: [Postgres over TLS](/guide/cli/configuration#postgres-over-tls).

<details>
<summary>All changes (7)</summary>

**Query builder**

- Add `explain(format, options)` to the select, insert, update, and delete builders. It puts `explain` before the query, with a `format` (`ExplainFormat`) and raw `options` such as `analyze`, and `execute` returns the plan: [Explain a query](/guide/query-builder/raw-sql#explain-and-modify-end). ([#83](https://github.com/riipandi/kiseri/pull/83))
- Add `modify_end` to the select, insert, update, and delete builders, to add SQL after the statement: [Explain a query](/guide/query-builder/raw-sql#explain-and-modify-end). ([#83](https://github.com/riipandi/kiseri/pull/83))
- Add multi-table updates and deletes for MySQL and MariaDB: `update_table` and `delete_from` take an array or a `Vec` of tables, as in `update_table(["wizard", "house"])`. Postgres and SQLite refuse them with `UnsupportedClause` at `compile()`, through the new `Clause::MultiTableUpdate` and `Clause::MultiTableDelete`, and SQLite refuses an `explain` format through `Clause::ExplainFormat`: [MySQL writes](/guide/query-builder/writes#mysql-writes). ([#83](https://github.com/riipandi/kiseri/pull/83))
- Breaking: `UpdateQueryNode.table` is now `tables`, a `Vec` of tables, and `SelectQueryNode`, `InsertQueryNode`, `UpdateQueryNode`, and `DeleteQueryNode` have new fields for `explain` and `modify_end` (`explain`, `end_modifiers`, and `raw_end_modifiers` on the select node). Code that builds these nodes with a struct literal, or reads `table`, needs a change. ([#83](https://github.com/riipandi/kiseri/pull/83))

**MySQL**

- Add `MysqlDriverBuilder::root_certificate` and `kiseri_mysql::connect_with`, to trust the root certificate of a private authority: [MySQL driver](/guide/drivers/official/mysql#tls). ([#83](https://github.com/riipandi/kiseri/pull/83))

**CLI**

- Let the `kiseri` command check the certificate of a server signed by a private authority: `sslrootcert=<path>` in a `postgres://`, `mysql://`, or `mariadb://` URL names a PEM file with its root certificate. The command reads the file once, and a missing or empty file fails with an error that names the path and leaves the URL out. `sslmode=verify-ca` is now supported on Postgres: it checks the certificate chain and not the host name: [Configuration](/guide/cli/configuration#postgres-over-tls). ([#83](https://github.com/riipandi/kiseri/pull/83))
- Correct a claim of the v0.4.0 pages: `verify_identity=false` in a MySQL or MariaDB URL does not skip the host name check, so there is no `verify-ca` for them yet. ([#83](https://github.com/riipandi/kiseri/pull/83))

</details>

## v0.4.0

_Dec 21, 2026_

Kiseri runs on MariaDB, and the `kiseri` command reaches it and Postgres over TLS. One change breaks code that embeds the CLI: `Context::connect` is now `async`.

**Highlights**

- Run queries on MariaDB 10.11 and newer, with `returning` on an insert and a delete: [MariaDB driver](/guide/drivers/official/mariadb).
- Let `kiseri_mysql::connect(url)` read whether the server is MySQL or MariaDB and pick the dialect: [MariaDB driver](/guide/drivers/official/mariadb).
- Point the `kiseri` command at MariaDB, and at Postgres over TLS with `sslmode`: [The database URL](/guide/cli/configuration#the-database-url).

<details>
<summary>All changes (6)</summary>

**MariaDB**

- Add `MariadbDialect` to `kiseri-mysql`, with the MariaDB differences: `returning` on an insert and a delete (an update refuses it at `compile()`, because MariaDB rejects it), `create index if not exists` and `drop index if exists`, and no lateral join, no `for share`, and no JSON path or operator chain (`->` and `->>`), which it refuses at `compile()`. `kiseri::query_compiler::Clause` gains `ForShare` and `JsonOperatorChain` for the last two. A failed check constraint is error 4025 and a `CheckViolation`. ([#78](https://github.com/riipandi/kiseri/pull/78))
- Add `kiseri_mysql::connect(url)`, which opens the driver, reads whether the server is MySQL or MariaDB from its version, and returns an `AnyMysqlDialect` holding the matching dialect. `MysqlDialect::new` and `MariadbDialect::new` still pick the flavor yourself, and a pick that does not match the server only logs a `tracing` warning. ([#78](https://github.com/riipandi/kiseri/pull/78))
- Connect `MysqlDriver` to a MariaDB server, which v0.3.0 refused, and read a `mariadb://` URL as `mysql://`. ([#78](https://github.com/riipandi/kiseri/pull/78))

**CLI**

- Let the `kiseri` command connect to MariaDB: it accepts `mariadb://` URLs, and on a `mysql://` or `mariadb://` URL it reads from the server whether it is MySQL or MariaDB, so `schema:generate` and the other commands use the right dialect. `database:create`, `database:drop`, and `database:reset` work on MariaDB. ([#78](https://github.com/riipandi/kiseri/pull/78))
- Connect the `kiseri` command to Postgres over TLS: the `sslmode` of a `postgres://` URL decides. `disable` stays in the clear, `prefer` (the default when the URL has no `sslmode`) uses TLS when the server offers it, and `require` insists on it, both without checking the certificate, as libpq does. `verify-full` checks the certificate and the host name against the bundled Mozilla roots. `allow`, `verify-ca`, and any other value are refused with an error, and a private CA cannot be named yet. ([#78](https://github.com/riipandi/kiseri/pull/78))
- Breaking: `Context::connect` in `kiseri-cli` is now `async`, so write `context.connect().await?`. A `mysql://` or `mariadb://` URL gets the dialect of the server it reaches, which means the call reaches the server and a wrong host or password fails there. Call it inside a tokio runtime. ([#78](https://github.com/riipandi/kiseri/pull/78))

</details>

## v0.3.1

_Dec 20, 2026_

A `stream_as` stream that hits a row it cannot decode no longer holds its connection until it is dropped. Upgrade if you read rows with `stream_as` inside a transaction.

**Streams**

- Fix a `stream_as` stream that stopped on a row it could not decode: it kept its connection until it was dropped, and the drop cancelled the query and aborted an enclosing transaction. The next poll after the decode error now reads and discards the rest of the result, gives the connection back, and returns `None`, as a database error does. ([#74](https://github.com/riipandi/kiseri/pull/74))

## v0.3.0

_Dec 20, 2026_

Kiseri runs on MySQL, and the `kiseri` command reaches it, over TLS too.

**Highlights**

- Run queries on MySQL 8.4 and newer, through a pool with timeouts and optional TLS: [MySQL driver](/guide/drivers/official/mysql).
- Write the MySQL forms of insert, update, delete, and alter table: `ignore`, `on_duplicate_key_update`, `order_by` and `limit` on an update and a delete, `modify_column`, `add_index`, and `unsigned`: [Insert, update, delete, and merge](/guide/query-builder/writes#mysql-writes).
- Point the `kiseri` command at a MySQL server: [The `kiseri` command](/guide/cli).
- Know what a migration does on a database that cannot roll DDL back: [Databases that cannot roll back DDL](/guide/migrations#databases-that-cannot-roll-back-ddl).

<details>
<summary>All changes (15)</summary>

**General**

- Breaking: the node structs `InsertQueryNode`, `UpdateQueryNode`, `DeleteQueryNode`, `ColumnDefinitionNode`, and `AlterTableNode` have new fields, and `AlterTableColumnAlterationNode` has a new variant, `ModifyColumn`. Code that builds these nodes with a struct literal, or matches that enum without a catch-all arm, needs a change. ([#71](https://github.com/riipandi/kiseri/pull/71))

**MySQL**

- Add `kiseri-mysql`, which runs Kiseri on MySQL with `MysqlDriver::connect` and `builder` (`max_size`, `wait_timeout`, `statement_cache_size`), on `mysql_async` and tokio. The dialect compiles with backticks and `?`, and the compiler refuses what MySQL cannot run (`returning`, `on conflict`, `full join`, `filter (where ..)`, `materialized`, and more) with `Error::UnsupportedClause`. See [MySQL driver](/guide/drivers/official/mysql). ([#71](https://github.com/riipandi/kiseri/pull/71))
- Add the `tls` feature, which turns on TLS 1.2 and 1.3 on `rustls` with `ring`. The URL asks for it with `require_ssl=true`, and `verify_ca=false` or `verify_identity=false` loosens the check. ([#71](https://github.com/riipandi/kiseri/pull/71))
- Cancel a dropped query with `KILL QUERY` from a second connection, and reset the connection before it goes back to the pool. A dropped future does not leave a connection one answer behind. ([#71](https://github.com/riipandi/kiseri/pull/71))
- Set each connection up the same way: `utf8mb4`, `time_zone` of `+00:00`, `NO_BACKSLASH_ESCAPES` out of `sql_mode`, and an `update` that counts the rows it matched. ([#71](https://github.com/riipandi/kiseri/pull/71))
- Refuse a MariaDB server, and a `mariadb://` URL, with a message that names v0.4.0, where MariaDB support arrives. ([#71](https://github.com/riipandi/kiseri/pull/71))
- Take the migration lock with `get_lock`, polled so a waiting migrator never blocks. A migration runs with no transaction, because MySQL commits each DDL statement at once, so one that fails halfway leaves its earlier statements applied. ([#71](https://github.com/riipandi/kiseri/pull/71))

**Query builder**

- Add `InsertQueryBuilder::ignore` (`insert ignore`), `on_duplicate_key_update`, and `on_duplicate_key_update_expr`. SQLite and Postgres refuse them. ([#71](https://github.com/riipandi/kiseri/pull/71))
- Add `order_by` and `limit` to the update and delete builders. SQLite and Postgres refuse them. ([#71](https://github.com/riipandi/kiseri/pull/71))
- Add `modify_column`, `modify_column_with`, and `add_index` on `alter_table`, and `unsigned` on a column. SQLite and Postgres refuse them. ([#71](https://github.com/riipandi/kiseri/pull/71))
- Add `Clause` variants for what a dialect can refuse (`InsertReturning`, `OnConflict`, `FullJoin`, `FilterWhere`, `MaterializedCte`, and others), so an unsupported clause is an `Error::UnsupportedClause` at `compile()` and not a server error. SQLite and Postgres accept all of them, so their SQL does not change. ([#71](https://github.com/riipandi/kiseri/pull/71))
- Add `DefaultQueryCompiler::get_cast_data_type` and `DialectAdapter::current_schema_query`, two hooks that a dialect with its own cast type or its own schema query overrides. The migrator builds its statements from nodes now, so the SQL it sends on SQLite and Postgres is the same text as before. ([#71](https://github.com/riipandi/kiseri/pull/71))

**CLI**

- Add the `mysql` feature of `kiseri-cli`, on by default, and `mysql://` URLs. `database:create`, `database:drop`, and `database:reset` work on MySQL, and `database:drop` refuses the server's own databases. `schema:generate` writes every MySQL column as `kiseri::Value`. ([#71](https://github.com/riipandi/kiseri/pull/71))
- Reach a remote MySQL server over TLS with `require_ssl=true`. The certificate is checked against the bundled `webpki-roots`, and a server with a certificate of its own needs `verify_ca=false`: see [MySQL over TLS](/guide/cli/configuration#mysql-over-tls). ([#71](https://github.com/riipandi/kiseri/pull/71))
- Refuse a `mariadb://` URL until v0.4.0, with a message that does not repeat the URL. ([#71](https://github.com/riipandi/kiseri/pull/71))

</details>

## v0.2.0

_Dec 18, 2026_

Kiseri runs on Turso and libSQL, and the `kiseri` command reaches both. The minimum Rust version is now 1.90.

**Highlights**

- Run queries on an embedded Turso database, with encryption at rest, MVCC, and sync with Turso Cloud: [Turso driver](/guide/drivers/official/turso).
- Run queries on a remote libSQL database, a `libsql-server` or Turso Cloud, through a pool with timeouts: [libSQL driver](/guide/drivers/official/libsql).
- Point the `kiseri` command at a Turso file or a libSQL server: [The `kiseri` command](/guide/cli).
- Run the `kiseri` command from a container image on GHCR: [Docker](/guide/installation#docker).
- Kiseri needs Rust 1.90 or later, up from 1.89 (a breaking change: see General).

<details>
<summary>All changes (17)</summary>

**General**

- Breaking: raise the minimum supported Rust version to 1.90, which the new dependencies need. Update your toolchain before you move to this release. ([#64](https://github.com/riipandi/kiseri/pull/64))

**Schema and migrations**

- Breaking: `DialectAdapter::acquire_migration_lock` now returns a `MigrationLock`, `release_migration_lock` takes it, and a new `renew_migration_lock` runs as the first statement of every migration, inside its transaction. A custom adapter that overrides the lock methods must change; one that overrides none needs nothing. The new `MigrationError::LockLost` says another run took the lock. ([#64](https://github.com/riipandi/kiseri/pull/64))

```rust
// Before
fn acquire_migration_lock<'a>(&'a self, db: &'a QueryCreator) -> BoxFuture<'a, Result<()>> { /* ... */ }
fn release_migration_lock<'a>(&'a self, db: &'a QueryCreator) -> BoxFuture<'a, Result<()>> { /* ... */ }

// After: carry your own state in the lock, and check it when the migrator renews it
fn acquire_migration_lock<'a>(&'a self, db: &'a QueryCreator) -> BoxFuture<'a, Result<MigrationLock>> {
    /* take the lock, then */ Box::pin(async move { Ok(MigrationLock::new(owner_id)) })
}
fn renew_migration_lock<'a>(&'a self, db: &'a QueryCreator, lock: &'a MigrationLock) -> BoxFuture<'a, Result<()>> { /* Err(MigrationError::LockLost.into()) when lost */ }
fn release_migration_lock<'a>(&'a self, db: &'a QueryCreator, lock: MigrationLock) -> BoxFuture<'a, Result<()>> { /* ... */ }
```

**CLI**

- Add the CLI image on GHCR: `ghcr.io/riipandi/kiseri` for `linux/amd64` and `linux/arm64`, tagged `X.Y.Z`, `X.Y`, and `latest` (the newest release), pushed by each release tag. See [Docker](/guide/installation#docker). ([#64](https://github.com/riipandi/kiseri/pull/64))
- Add the Cargo features `turso` and `libsql` to `kiseri-cli`. They are off by default, and the release binary and the Docker image have both on. ([#64](https://github.com/riipandi/kiseri/pull/64))
- Add Turso URLs: `turso:<path>`, `turso://<path>`, and `turso::memory:`. `database:create`, `database:drop`, and `database:reset` work on a Turso file. ([#64](https://github.com/riipandi/kiseri/pull/64))
- Add libSQL URLs over `http://`, with the token from `TURSO_AUTH_TOKEN` (environment or `.env`) or an `authToken` query parameter. The token never shows in output, and a URL that holds a user, a password, or a fragment is refused, as is an `authToken` in a `sqlite:` or `turso:` URL. The `TURSO_AUTH_TOKEN` variable is sent only to a local host (`localhost`, `*.localhost`, or a loopback address) or over TLS, and an `http://` URL to any other host is refused. The command warns when an `authToken` in the URL goes in clear text to such a host. `database:create`, `database:drop`, and `database:reset` refuse a libSQL URL. ([#64](https://github.com/riipandi/kiseri/pull/64))
- Refuse `libsql://` and `https://` URLs with a message that says the build carries no TLS connector. This waits until `libsql` moves to `hyper` 1. ([#64](https://github.com/riipandi/kiseri/pull/64))

**Turso/libSQL**

- Add `kiseri-turso`, which runs Kiseri on an embedded Turso database (`turso` 0.9.0-pre.10) with `TursoDriver::open`, `in_memory`, and `builder`. It keeps one connection on a thread of its own, so it needs no async runtime, and it takes the SQLite dialect, which it re-exports as `SqliteDialect`. See [Turso driver](/guide/drivers/official/turso). ([#64](https://github.com/riipandi/kiseri/pull/64))
- Add `TursoDriverBuilder::encryption(cipher, hex_key)`, which creates and opens a file encrypted at rest. A bad cipher or key fails `build`, and the key stays out of `Debug` output and errors. Turso calls the feature experimental: the file header is not encrypted, and the key cannot be rotated. ([#64](https://github.com/riipandi/kiseri/pull/64))
- Add `TursoDriverBuilder::mvcc(true)`, which switches the file to multi-version concurrency control. Start a concurrent transaction with `begin concurrent`; two writers on the same row get a `Write-write conflict` error. ([#64](https://github.com/riipandi/kiseri/pull/64))
- Add the `sync` feature, with `TursoDriverBuilder::sync(url, token)` and `pull_timeout`, and `TursoSync` (`pull`, `push`, `checkpoint`, `stats`), which keep a local file in step with a remote Turso database. `pull_timeout` is 30 seconds by default. The feature adds `tokio`, `hyper`, and `rustls`. The tests ran against a local sync server, never Turso Cloud. ([#64](https://github.com/riipandi/kiseri/pull/64))
- Add `acquire_timeout` for a caller that waits for the connection. A second caller past it gets `Error::ConnectionBusy`. ([#64](https://github.com/riipandi/kiseri/pull/64))
- Pin `turso` to the pre-release `=0.9.0-pre.10`, the first one that can interrupt a running statement. Turso calls its engine a beta, so a release of it can change behavior. ([#64](https://github.com/riipandi/kiseri/pull/64))
- Add `kiseri-libsql`, which runs Kiseri on a remote libSQL database (`libsql` 0.10.0) over HTTP with `LibsqlDriver::connect` and `builder`. It keeps a pool of its own (4 connections, a 5 second wait, and a 30 second request timeout, all adjustable) and needs tokio. See [libSQL driver](/guide/drivers/official/libsql). ([#64](https://github.com/riipandi/kiseri/pull/64))
- Add `LibsqlDriver::with_database(database)`, which takes a `libsql::Database` you built. A TLS connector for `https://` and `libsql://` (Turso Cloud) and a namespace reach the driver this way, because the built-in connector speaks plain `http://` only. ([#64](https://github.com/riipandi/kiseri/pull/64))
- Add a migration lock. The migrator keeps one row in the table `kiseri_migration_lock`, so two runs on the same database take turns. The lock is a lease of 60 seconds that the migrator renews at the start of every migration, and a run whose lock another run took over stops with `MigrationError::LockLost` before it runs the next migration. A run that dies leaves the lock, and the next run takes it over after the lease lapses. To free it at once, run `update kiseri_migration_lock set locked_at = 0`. A migration that runs longer than the lease while another migrator waits can be taken over. See [libSQL](/guide/drivers/official/libsql#migrations). ([#64](https://github.com/riipandi/kiseri/pull/64))
- Bound each request: one that passes the request timeout fails with `Error::Driver` and its connection is discarded. A transaction that the server ends (idle for 10 seconds, or older than 5 while another connection wants the write lock) fails with `Error::TransactionAborted`. ([#64](https://github.com/riipandi/kiseri/pull/64))

</details>

## v0.1.0

_Dec 18, 2026_

The first release. You can build queries, run them on SQLite and Postgres, change schemas, run migrations, and drive it from a `kiseri` command. Install it from crates.io ([Installation](/guide/installation)).

**Highlights**

- Build select, insert, update, and delete queries with joins, functions, window functions, CTEs, upserts, JSON, and merge, and get SQL with bound parameters: [Query builder](/guide/query-builder). Rewrite them with [plugins](/guide/plugins).
- Run them on SQLite or Postgres and read rows into your own structs: [Running queries](/guide/running-queries). Check a filter's value type at compile time with `#[derive(Table)]`, or write the structs from your database: [Typed queries](/guide/typed-queries).
- Run the Postgres driver on tokio, smol, or any runtime you implement: [Drivers](/guide/drivers).
- Use transactions and savepoints, stream large results, and cancel a query by dropping it: [Transactions](/guide/transactions).
- Create and alter tables, read a database's schema, and run migrations from SQL or Rust: [Migrations](/guide/migrations).
- Run migrations, seeds, and one-off queries from the terminal: [The `kiseri` command](/guide/cli).

<details>
<summary>All changes (142)</summary>

**General**

- Add the `Value` and `Error` types. `Error` is `Clone` but not `PartialEq`, so match on a variant; the variants are in [Errors](/guide/operations/errors). ([#6](https://github.com/riipandi/kiseri/pull/6))
- Add the operation-node tree, with `OperationNodeTransformer` and `OperationNodeVisitor` to rewrite or inspect a query. ([#6](https://github.com/riipandi/kiseri/pull/6))
- Add the driver contracts `Driver`, `DatabaseConnection`, and `QueryResult` in `kiseri::driver`, object-safe with boxed futures. See [Drivers](/guide/drivers). ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add `execute`, `execute_take_first`, `execute_take_first_or_throw`, and an `_as` variant of each for any `FromRow` type, on the four builders. See [Running queries](/guide/running-queries). ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add `execute_result` on the write builders, returning an `InsertResult`, `UpdateResult`, or `DeleteResult`. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add `Error::NoDriver` for a `compile_only()` dialect that is asked to run a query. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add `Row`, which reads a column by name or position with `get`. A decode error names the column, and `FromValue` range-checks integers. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add `FromRow`, and the `DatabaseError` trait with `DatabaseErrorKind`. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add `#[derive(FromRow)]` (feature `macros`, from `kiseri-macros`) for structs with named fields. Each field reads the column of the same name, and errors point at the field. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add the `#[kiseri(...)]` attributes: `rename_all` on the struct (`snake_case`, `lowercase`, `UPPERCASE`, `camelCase`, `PascalCase`, `SCREAMING_SNAKE_CASE`, `kebab-case`), and `rename`, `default`, `flatten`, `try_from = "Type"`, and `json` (needs the `json` feature) on a field. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add `Value::Json`, `Value::Uuid`, `Value::Date`, `Value::Time`, `Value::DateTime`, and `Value::Timestamp`, behind the `json` (`serde_json`), `uuid`, and `jiff` features. None is on by default, and each has `From` and `FromValue`. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add decoding of the JSON and jiff types from text, and of `Uuid` from text or 16 bytes, which is what SQLite returns. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add `serde_json::Value`, `uuid::Uuid`, and the `jiff` date, time, and timestamp types as operands of `and_where`, `having`, `set`, and `sql::val`, bound as parameters with no `Value::from` wrapper. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add `stream(chunk_size)` and `stream_as::<T>(chunk_size)` on the four builders. They return a `futures_core::Stream` of rows, read `chunk_size` at a time. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add `Kiseri::transaction().execute(async |trx| ...)`, which commits when the closure returns `Ok` and rolls back on `Err`. See [Transactions](/guide/transactions). ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add `TransactionBuilder`, which `Kiseri::transaction()` returns, with `set_isolation_level` and `set_access_mode` before `execute`. SQLite ignores both. See [A transaction in a closure](/guide/transactions/closure#isolation-level-and-access-mode). ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add `Kiseri::start_transaction()`, a builder (`set_isolation_level`, `set_access_mode`, `execute`) for a `ControlledTransaction` with `commit`, `rollback`, `savepoint`, `rollback_to_savepoint`, and `release_savepoint`. Savepoint names are quoted as identifiers. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add `Error::TransactionCommitted` for a committed transaction that is used again, and `Error::TransactionAborted` for a rolled-back or aborted one. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add `Kiseri::connection(async |conn| ...)`, which pins one connection for the closure. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add a rollback for a transaction that is dropped before it ends, run before its connection is used again. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add `CancelStrategy` (`IgnoreQuery`, `CancelQuery`, `KillSession`), set on the dialect (default `CancelQuery`) and per query with `.cancel_strategy(..)`. Dropping an execute future or a stream mid-flight applies it. See [Cancellation](/guide/operations/cancellation). ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add `Error::Cancelled` for a query the database cancelled, whoever asked. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add `begin_transaction`, `commit_transaction`, `rollback_transaction`, `before_query`, `abort_query`, and `transaction_ended` to `DatabaseConnection`, for a custom driver. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add the `tracing` feature (off by default): one event per executed query on the `kiseri::query` target, at `DEBUG` when it succeeds and `ERROR` when it fails. A stream emits one event when it ends or fails, and one with `outcome` `cancelled` when you drop it first. See [Logging queries](/guide/operations/logging). ([#8](https://github.com/riipandi/kiseri/pull/8), [#46](https://github.com/riipandi/kiseri/pull/46))
- Add the SQL, `duration_ms`, `rows`, `affected_rows`, `query_id`, and an `outcome` (`ok`, or the error kind) to each logged event. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add `Kiseri::log_parameters(true)` to include parameters in the events. Error messages never carry them, since a database can echo parameter values. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add the `driver` feature (on by default) to `kiseri-sqlite` and `kiseri-postgres`. Without it, `kiseri-sqlite` is the dialect alone and builds no `rusqlite`, and `kiseri-postgres` builds no `tokio-postgres`, `deadpool`, or `tokio`. The `json`, `uuid`, and `jiff` features work either way. ([#19](https://github.com/riipandi/kiseri/pull/19), [#20](https://github.com/riipandi/kiseri/pull/20))
- Add public `driver::NoDriver`, `migration::DEFAULT_MIGRATION_TABLE`, and `introspection::query`, so a dialect in another crate can build `compile_only()`, hide the migration table from its introspector, and run its own fixed statements. `query` takes the text as `AssertSqlSafe<&'static str>` and binds the values. ([#19](https://github.com/riipandi/kiseri/pull/19), [#20](https://github.com/riipandi/kiseri/pull/20))
- Breaking: import each dialect from its driver crate, as in `use kiseri_sqlite::{SqliteDialect, SqliteDriver};`. `SqliteDialect`, `SqliteQueryCompiler`, `SqliteAdapter`, `SqliteIntrospector`, and the Postgres four moved there, with no alias. `kiseri::dialect` keeps the `Dialect` and `DialectAdapter` traits. ([#19](https://github.com/riipandi/kiseri/pull/19), [#20](https://github.com/riipandi/kiseri/pull/20))
- Breaking: rename the `derive` feature to `macros`. It covers `#[derive(FromRow)]` and `migrations!`, with no alias. ([#28](https://github.com/riipandi/kiseri/pull/28), [#30](https://github.com/riipandi/kiseri/pull/30))
- Breaking: implement `Dialect::create_introspector`, now a required method. On a `compile_only()` dialect, introspection fails with `Error::NoDriver`. ([#12](https://github.com/riipandi/kiseri/pull/12))
- Add `acquire_migration_lock` and `release_migration_lock` to `DialectAdapter`. The default takes no lock. ([#12](https://github.com/riipandi/kiseri/pull/12))
- Fix a decode error for `bool` or an integer type that showed the number it read. It now says `expected bool, found integer` or `the integer is out of range for i8`. ([#23](https://github.com/riipandi/kiseri/pull/23), [#29](https://github.com/riipandi/kiseri/pull/29))
- Add `Plugin`, a trait with `transform_query` and `transform_result`, and `Kiseri::with_plugin`, `with_schema`, and `without_plugins`. Plugins run in the order installed, before a query compiles and after it runs, and a transaction keeps them. See [Plugins](/guide/plugins). ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add the plugins `WithSchema`, `CamelCase`, `DeduplicateJoins`, and `ParseJsonResults` (feature `json`) in `kiseri::plugin`. ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add `Display` for `QueryId`; the `tracing` event writes `query_id` through it. ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add the docs in Indonesian: the landing page and every guide page are translated, and the language switcher in the header picks between English and Indonesian. The release notes stay in English. ([#53](https://github.com/riipandi/kiseri/pull/53))
- Add support for Rust 1.89 and later. CI checks that version on every pull request, so the minimum only rises in a reviewed change. ([#58](https://github.com/riipandi/kiseri/pull/58))

**Query builder**

- Add the select, insert, update, and delete builders, started from `Kiseri`, with filters (`and_where`), joins, grouping, ordering, limits, and `returning`. See [Query builder](/guide/query-builder). ([#6](https://github.com/riipandi/kiseri/pull/6))
- Add `compile()`, which returns a `CompiledQuery` with the SQL and its parameters. Input errors surface there. ([#6](https://github.com/riipandi/kiseri/pull/6))
- Add `ExpressionBuilder` for nested conditions in `and_where_expr` and `having_expr`, and the `sql` helpers `raw`, `id`, `ref_`, `table`, `lit`, `val`, and `join`. ([#6](https://github.com/riipandi/kiseri/pull/6))
- Add `AssertSqlSafe`: `sql::raw` takes a string literal or text wrapped in it, so a dynamic string cannot reach the SQL unmarked. ([#6](https://github.com/riipandi/kiseri/pull/6))
- Add the same rule for `Op::custom` and `RawNode::new`. The fields of `RawNode` are private; `sql_fragments()` and `parameters()` read them. ([#6](https://github.com/riipandi/kiseri/pull/6))
- Add `UpdateQueryBuilder::set_expr(column, |eb| ...)`, which assigns an expression built by the `ExpressionBuilder`. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add the SQLite and Postgres compilers, and `SqliteDialect::compile_only()` and `PostgresDialect::compile_only()` to compile without a driver. ([#6](https://github.com/riipandi/kiseri/pull/6))
- Add parameter binding for every value, quoting for every identifier, `1 = 0` for `in ()` with an empty list, and `is null` for `= None`. ([#6](https://github.com/riipandi/kiseri/pull/6))
- Breaking: rename `where_`, `where_ref`, and `where_expr` to `and_where`, `and_where_ref`, and `and_where_expr` on the select, update, and delete builders, and `where_` and `where_expr` of `create_index` to `and_where` and `and_where_expr`. A second call joins with `and`, so the name says so. There is no `or_where`; write an `or` as `and_where_expr(|eb| eb.or(...))`. The SQL is unchanged. ([#28](https://github.com/riipandi/kiseri/pull/28), [#30](https://github.com/riipandi/kiseri/pull/30))
- Fix a unary minus over an operand whose text starts with `-`. It compiles to `- -1`, where Kysely writes `--1`, which SQL reads as a comment. ([#23](https://github.com/riipandi/kiseri/pull/23), [#29](https://github.com/riipandi/kiseri/pull/29))
- Add `as_` on an expression or a subquery, and `select_expr` to put the aliased results in the select list. See [Subqueries and aliased expressions](/guide/query-builder/select#subqueries-and-aliased-expressions). ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add an aliased subquery or aliased raw SQL as a table in `select_from`, `inner_join`, `left_join`, `right_join`, `full_join`, and `cross_join`. ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add `select_no_from`, and `cast`, `between`, `between_symmetric`, and `parens` on the expression builder. See [Casts, ranges, and parentheses](/guide/query-builder/expressions#casts-ranges-and-parentheses). ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add `inner_join_on`, `left_join_on`, `right_join_on`, and `full_join_on`, which take a closure with `on`, `on_ref`, `on_expr`, and `on_true`, so a join can have several conditions. See [Joins](/guide/query-builder/joins#joins). ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add `inner_join_lateral`, `left_join_lateral`, and `cross_join_lateral`, `update_table(..).from(..)`, and `delete_from(..).using(..)`, with the join methods on the update and delete builders. See [Lateral joins](/guide/query-builder/joins#lateral-joins). ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add `Error::UnsupportedClause`, which `compile()` returns for a clause the database cannot run, and `Error::InvalidJoin`, for a join with no condition or a join in an update or delete with no `from` or `using`. SQLite refuses lateral joins, `between symmetric`, and `delete ... using`. ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add `eb.fn_()` and `db.fn_()`, with `count`, `sum`, `avg`, `min`, `max`, `count_all`, `count_all_from`, `coalesce`, `call` for any function, and `agg` for any aggregate. Arguments are references: a string is a column, and a value goes through `eb.val`. See [Functions, aggregates, and case](/guide/query-builder/expressions#functions-aggregates-and-case). ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add `AggregateFunctionBuilder`, with `distinct`, `order_by`, `within_group_order_by`, `filter_where`, `filter_where_ref`, `filter_where_expr`, `over`, and `as_`. It also works as a `having` or `order_by` key and as the left side of a comparison. SQLite refuses `within_group_order_by` and `count_all_from` with `Error::UnsupportedClause`. ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add `eb.case()` and `eb.case_value(column)`, with `when`, `when_ref`, `when_expr`, `then`, `then_ref`, `then_expr`, `else_`, `else_ref`, `else_expr`, `end`, and `end_case`. A number, a boolean, and null in `then` and `else_` are written into the SQL; text is bound. ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add `Error::InvalidFunctionName`: a function name is written as it is, so `compile()` accepts only `name` or `schema.name` made of letters, digits, and underscores. Add `Error::InvalidCase` for a hand-built case with no `when` or a `when` with no `then`. ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add `union`, `union_all`, `intersect`, `intersect_all`, `except`, and `except_all` on the select builder. An operand is a query, an array or `Vec` of them, or a closure that returns either (`IntoSetOperands`); `eb.parens` writes the parentheses of an operand. SQLite refuses `intersect all`, `except all`, and a parenthesized operand with `Error::UnsupportedClause`. See [Set operations](/guide/query-builder/select#set-operations). ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add `with`, `with_recursive`, `with_materialized`, and `with_not_materialized` on `db` and `trx`: a common table expression, with an optional column list in the name (`"counting(n)"`), for select, insert, update, and delete. Any `with_recursive` makes the whole clause `with recursive`. See [Common table expressions](/guide/query-builder/select#common-table-expressions). ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add `InsertQueryBuilder::expression`, which inserts the rows of a query: `insert_into("t").columns(..).expression(select)`. ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add `on_conflict` on the insert builder, with an `OnConflictBuilder` closure: a target (`column`, `columns`, `constraint`, `expression`), then `do_nothing()` or `do_update_set()` with `set` and `set_expr`, and `and_where` for the target's index and the update. See [Upserts](/guide/query-builder/writes#upserts). ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add `Error::InvalidOnConflict` for an `on conflict` with two targets, no action, both actions, or `do update` with no assignment. ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add `or_abort`, `or_fail`, `or_ignore`, `or_replace`, and `or_rollback` on the insert builder and `replace_into` on `db`, for SQLite. Postgres refuses them with `Error::UnsupportedClause`. ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add `distinct_on` and the row locks `for_update`, `for_share`, `for_no_key_update`, `for_key_share`, `skip_locked`, and `no_wait` on the select builder, for Postgres. SQLite refuses them, and so it does `on conflict on constraint`, with `Error::UnsupportedClause`. See [Distinct on and row locks](/guide/query-builder/select#distinct-on-and-row-locks). ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add `eb.ref_json(column, JsonOp)`, which returns a `JsonPathBuilder` with `key`, `at`, `at_from_end`, and `as_`. `JsonOp` is `Arrow`, `ArrowText`, `ArrowPath`, or `ArrowTextPath`; the path forms run on SQLite only, and Postgres refuses them with `Error::UnsupportedClause`. A member name is escaped as a string literal. See [JSON columns](/guide/query-builder/expressions#json-columns). ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add `kiseri_postgres::helpers` and `kiseri_sqlite::helpers` with `json_array_from`, `json_object_from`, and `json_build_object`, so one query reads a parent row with its children as JSON. The SQLite helpers need named selections and return `Error::InvalidReference` for `select_all`. ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add `Expression::to_operation_node`, which returns the node an expression holds. ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add the JSON nodes `JsonReferenceNode`, `JsonPathNode`, `JsonPathLegNode`, and `JsonOperatorChainNode`, the `DefaultQueryCompiler::sanitize_json_path_member` hook, and `Clause::JsonPath`. ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add `merge_into` on `db` and `trx`, for Postgres: `using` or `using_on`, then `when_matched`, `when_not_matched`, and `when_not_matched_by_source` (each with `_and`, `_and_ref`, and `_and_expr`), then `then_delete`, `then_do_nothing`, `then_update_set`, or `then_insert_values`. `execute_result` returns a `MergeResult`. SQLite refuses `merge` with `Error::UnsupportedClause`. It works on every supported Postgres version (17 or newer). See [Merge into](/guide/query-builder/writes#merge-into). ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add `Error::InvalidMerge` for a merge with no `when`, an `update set` with no assignment, or an `insert` with no value. ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add `returning_expr` on the insert, update, delete, and merge builders, which takes aliased expressions as `select_expr` does. ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add the nodes `MergeQueryNode`, `MergeWhenNode`, `MergeMatch`, and `MergeAction`, `RootNode::Merge`, `JoinType::Using`, and `Clause::MergeInto`. ([#41](https://github.com/riipandi/kiseri/pull/41))
- Make `WithSchema` and `CamelCase` rewrite a merge query. ([#41](https://github.com/riipandi/kiseri/pull/41))
- Add `#[derive(Table)]` (feature `macros`), which gives a struct handles for its table and columns (`Wizard::TABLE`, `Wizard::FIRST_NAME`) that every builder takes in place of a name, and reads rows as `FromRow` does. See [Typed queries](/guide/typed-queries). ([#50](https://github.com/riipandi/kiseri/pull/50))
- Add a typed filter: with a column handle on the left, `and_where`, `set`, and the join shorthands accept only values of the column's type, and `and_where_ref` and the joins check that two handles hold the same type, so a nullable key meets the key it points at. A string on the left takes any value, as before. ([#50](https://github.com/riipandi/kiseri/pull/50))
- Add the `New<Name>` and `<Name>Patch` structs of `#[derive(Table)]`, `UpdateQueryBuilder::set_from`, and the attributes `generated`, `db_default`, and `updatable`; `insert_into`, `update_table`, `delete_from`, and `merge_into` take a handle or a name. `IntoRow` and `IntoAssignments` are the traits behind them. See [Insert and update structs](/guide/typed-queries/writes). ([#50](https://github.com/riipandi/kiseri/pull/50))
- Add `Expression::execute(&db)`, `execute_as::<T>(&db)`, and `execute_result(&db)`, which run a raw expression such as `sql::raw("create view ...")` as a whole statement on a `Kiseri`, a transaction, or the `QueryCreator` a Rust migration receives, so a migration can run DDL the schema builders do not write. `execute_result` also returns the number of affected rows and the insert id. See [Run a statement](/guide/query-builder/raw-sql#run-a-statement). ([#58](https://github.com/riipandi/kiseri/pull/58))

**Schema and migrations**

- Add `db.schema()` (also on a transaction) with `create_table`, `alter_table`, `drop_table`, `create_index`, and `drop_index`, each with `compile()` and `execute()`. See [Schema builders](/guide/schema). ([#12](https://github.com/riipandi/kiseri/pull/12))
- Add columns through `add_column` or `add_column_with` and a closure (`primary_key`, `not_null`, `unique`, `references`, `on_delete`, `default_to`, `check`, `generated_always_as`, and more), and constraint methods with `_with` variants on tables and alter statements. ([#12](https://github.com/riipandi/kiseri/pull/12))
- Add a fixed list of data types as text, so a typo is `Error::InvalidDataType`. Any other type goes through an expression. ([#12](https://github.com/riipandi/kiseri/pull/12))
- Add escaping of a text default for the dialect (`E'...'` on Postgres). ([#12](https://github.com/riipandi/kiseri/pull/12))
- Add `Error::InvalidColumnDefinition` for an option that needs another, such as `on_delete` without `references`. ([#12](https://github.com/riipandi/kiseri/pull/12))
- Add `db.introspection()` with `get_schemas()`, `get_tables()`, and `get_tables_with(DatabaseMetadataOptions)`. They return each table or view with its columns: type, nullability, default, and auto-increment. ([#12](https://github.com/riipandi/kiseri/pull/12))
- Add a filter in introspection that leaves out the migrator's own table and SQLite's `sqlite_` tables unless `with_internal_tables` is set. ([#12](https://github.com/riipandi/kiseri/pull/12))
- Add `DatabaseMetadataOptions::migration_table`, which names the migrator's table (`table` or `schema.table`), so the introspector hides the table you set with `Migrator::table`. Kysely hides only its default names. ([#23](https://github.com/riipandi/kiseri/pull/23), [#29](https://github.com/riipandi/kiseri/pull/29))
- Breaking: write `DatabaseMetadataOptions { with_internal_tables: true, ..Default::default() }`. The struct has a second field now. ([#23](https://github.com/riipandi/kiseri/pull/23), [#29](https://github.com/riipandi/kiseri/pull/29))
- Add `Migration`: a SQL file or a Rust migration (`up`, optional `down`), named `<version>_<name>` with a sequence or a timestamp version and run in numeric order. See [Migrations](/guide/migrations). ([#12](https://github.com/riipandi/kiseri/pull/12))
- Add the SQL markers `-- +kiseri-up`, `-- +kiseri-down`, `-- +kiseri-no-transaction`, `-- +kiseri-statement-begin`, and `-- +kiseri-statement-end`. ([#12](https://github.com/riipandi/kiseri/pull/12))
- Breaking: write the markers in lowercase kebab-case. The goose-style spelling (`-- +kiseri Up`, `NO TRANSACTION`, `StatementBegin`) is a parse error that names the marker to use, so rewrite the marker lines of existing files. ([#28](https://github.com/riipandi/kiseri/pull/28), [#30](https://github.com/riipandi/kiseri/pull/30))
- Add `read_sql_dir`, which reads SQL files at run time, and `kiseri::migrations!` (feature `macros`), which embeds a folder of SQL and Rust files at compile time. Add `println!("cargo:rerun-if-changed=migrations");` to `build.rs` so a new file is noticed.
- Add the `Migrator` with `migrate_to_latest`, `migrate_up`, `migrate_down(n)`, `migrate_to(name)`, `rollback_batch`, `reset`, and `status`, the hooks `on_migrating`, `on_migrated`, and `on_failed`, and the options `table`, `allow_unordered`, and `ignore_checksum`. ([#12](https://github.com/riipandi/kiseri/pull/12))
- Add batches: a run applies migrations in batches, each in its own transaction with its row in the `kiseri_migration` table. ([#12](https://github.com/riipandi/kiseri/pull/12))
- Add a SHA-256 checksum check of every applied file. A run fails before it changes anything when a file changed, is missing, is out of order, or has no `down` for a rollback, as `Error::Migration(MigrationError)`. ([#12](https://github.com/riipandi/kiseri/pull/12))
- Add `migration::split_statements(text)`, which splits a SQL script with the parser that reads a migration's up section, so `-- +kiseri-statement-begin` and `-- +kiseri-statement-end` keep a function body whole. The `-- +kiseri-up`, `-- +kiseri-down`, and `-- +kiseri-no-transaction` markers are an error in a script. ([#14](https://github.com/riipandi/kiseri/pull/14))
- Add `migration::Seed` (`Seed::sql`, `Seed::rust`, `validate`, `run`) and `kiseri::seeds!` (feature `macros`), which embeds a folder of `.sql` and `.rs` seeds in file name order. A Rust seed defines `pub async fn seed(db: &QueryCreator) -> Result<()>`, and each seed runs in a transaction of its own. See [Seeds](/guide/cli/seeds#rust-seeds). ([#46](https://github.com/riipandi/kiseri/pull/46))

**CLI**

- Add `kiseri init`, which writes `kiseri.toml` and a migrations folder, and `kiseri completions <shell>`. See [The `kiseri` command](/guide/cli). ([#14](https://github.com/riipandi/kiseri/pull/14))
- Add the database from `--database-url`, `database_url` in `kiseri.toml`, or `DATABASE_URL` in the environment or a `.env` file beside the config. ([#14](https://github.com/riipandi/kiseri/pull/14))
- Add `kiseri.toml` discovery: the nearest one at or above the working directory (`-c` names one, `-D, --dir` changes directory). Values may read `${VAR}`, and an unknown key is an error. ([#14](https://github.com/riipandi/kiseri/pull/14))
- Add URL schemes that pick the driver: `postgres://`, `postgresql://`, `sqlite:<path>`, and `sqlite::memory:`. Each driver is a Cargo feature of `kiseri-cli`, both on by default. Postgres connections have no TLS. ([#14](https://github.com/riipandi/kiseri/pull/14))
- Add `migration:create` (a template from the name, `--timestamp`, `--rust`), `migration:run` (`--seed`, `--allow-unordered`, `--ignore-checksum`), `migration:rollback` (the last batch, `--step N`, `--to <name>`), `migration:reset`, `migration:fresh`, `migration:status`, and `migration:fix`. ([#14](https://github.com/riipandi/kiseri/pull/14))
- Change the sequential migration prefix to eight digits: `migration:create` writes `00000001_create_house_table.sql` and `migration:fix` renumbers timestamp files the same way. A version still reads any number of digits, so a file named `000001_…` keeps working beside the new ones.
- Add a check that one set of migrations uses sequence numbers or timestamps, never both: `migration:run` and the other commands that run migrations, `read_sql_dir`, and `kiseri::migrations!` (at compile time) refuse a mix and name a file of each kind, and `migration:create` refuses to write the other kind into a folder. `migration:fix` still reads a mixed folder and renumbers it into the sequence.
- Add a confirmation to `migration:reset`, `migration:fresh`, `database:drop`, and `database:reset`: they ask for the database name unless it is local or `--force` is given, and without a terminal they fail before connecting. ([#14](https://github.com/riipandi/kiseri/pull/14))
- Add `seed:create` and `seed:run` (`--only <name>`), which run SQL files in name order, each in its own transaction. ([#14](https://github.com/riipandi/kiseri/pull/14))
- Add `database:create`, `database:drop`, and `database:reset` for Postgres (through the `postgres` database) and SQLite files. ([#14](https://github.com/riipandi/kiseri/pull/14))
- Add `kiseri sql "<query>"`, which prints a text table, or one JSON array of row objects with `--json`. ([#14](https://github.com/riipandi/kiseri/pull/14))
- Add a hand-off of Rust migrations to the command in `[migrations] runner`: a binary of yours that calls `kiseri_cli::run(kiseri::migrations!("migrations"), kiseri::seeds!("seeds"))`. ([#14](https://github.com/riipandi/kiseri/pull/14))
- Add Rust seeds: `seed:create --rust` writes one, `seed:run` and the `--seed` flags of `migration:run` and `migration:fresh` go to `[migrations] runner` when the seeds folder holds an `.rs` file, and `kiseri_cli::run(migrations, seeds)` takes the embedded seeds beside the migrations (pass `Vec::new()` for none). See [Seeds](/guide/cli/seeds#rust-seeds). ([#46](https://github.com/riipandi/kiseri/pull/46), [#47](https://github.com/riipandi/kiseri/pull/47))
- Add the global flags `-D, --dir <DIR>`, which runs as if started in that directory, and `--env-file <FILE>`, which loads that file instead of the `.env` beside the config and lets its values win over the process environment. See [Configuration](/guide/cli/configuration#naming-an-env-file). ([#52](https://github.com/riipandi/kiseri/pull/52))
- Add `kiseri-cli` as a library (`Cli`, `Command`, `MigrationCommand`, `SeedCommand`, `DatabaseCommand`, `GlobalArgs`, `Context`, `execute`, `run`, `CliError`), so your own clap CLI can `#[command(flatten)]` its commands. ([#14](https://github.com/riipandi/kiseri/pull/14))
- Add `kiseri schema:generate`, which writes a `#[derive(Table)]` struct for every table and view of the database to `[schema] output` (default `src/schema.rs`), `--output <file>`, or stdout (`--stdout`). See [Schema commands](/guide/cli/schema). ([#50](https://github.com/riipandi/kiseri/pull/50))

**SQLite**

- Add `SqliteDriver` (`open`, `in_memory`, `acquire_timeout`), which runs queries on `rusqlite` 0.44 (bundled SQLite) through one connection on a dedicated thread, with no async runtime. See [Drivers](/guide/drivers). ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add `Error::ConnectionBusy` for a second caller that waits longer than the acquire timeout: 5 seconds by default, and `Duration::MAX` is accepted. Using the outer `Kiseri` inside a transaction returns it too, where Kysely hangs. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add `insert_id` (`last_insert_rowid`) and `num_affected_rows` (`changes`) to results. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add `DatabaseErrorKind` for constraint failures: unique and primary key, foreign key, not null, and check. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add `stream_query`, which yields rows in chunks through a bounded buffer. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add binding for the `json`, `uuid`, and `jiff` features: JSON as text, UUID as a 16-byte blob, dates as ISO 8601 text, and timestamps as RFC 3339 text in UTC. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add transactions, savepoints, and cancellation through `InterruptHandle::interrupt`. `KillSession` behaves like `CancelQuery`. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add sixteen runnable example crates in `examples/`, from a first query to joins, `FromRow`, transactions, raw SQL, schema builders, migrations (read at run time, and embedded with `migrations!`), streaming, and the `json`, `uuid`, and `jiff` value types, and one that runs on Postgres and skips itself without `DATABASE_URL`. See [Examples](/guide/examples). ([#17](https://github.com/riipandi/kiseri/pull/17), [#18](https://github.com/riipandi/kiseri/pull/18), [#27](https://github.com/riipandi/kiseri/pull/27), [#58](https://github.com/riipandi/kiseri/pull/58))
- Fix the cancel threads of an aborted query. They end when the worker thread dies, where they woke every 5 ms for as long as a driver handle lived. ([#23](https://github.com/riipandi/kiseri/pull/23), [#29](https://github.com/riipandi/kiseri/pull/29))

**Postgres**

- Require Postgres 17 or newer. CI runs the Postgres suite on 17, 18, and 19, and the window is the current major and at most three back, never below 17. See [Supported versions](/guide/drivers/official/postgres#supported-versions).
- Add `PostgresDriver::connect(url)` (a pooled, TLS-free connection on tokio) and `PostgresDriver::builder(url)`, which run Kiseri queries on PostgreSQL. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add parameter binding by the type the server reports (`i64` to `int2`, `int4`, or `int8`, and `f64` to `float4`, `float8`, or `numeric`), and binary decoding of rows by column type. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add `DatabaseErrorKind` mapping by SQLSTATE, and `PostgresError` for the rest. Its text leaves out the server's `DETAIL` and `HINT`, which name the row's values; `db_error()` still returns them. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add `stream_query`, which reads a portal inside a transaction. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add native binding for the `json`, `uuid`, and `jiff` features. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add transactions with an isolation level and access mode, and savepoints. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add cancellation: `CancelQuery` runs `pg_cancel_backend` and `KillSession` runs `pg_terminate_backend` on another pooled connection. `KillSession` also drops the connection from the pool, and a pool of one falls back to a cancel request and closes the connection. ([#8](https://github.com/riipandi/kiseri/pull/8))
- Add the `Runtime` trait (`spawn`, `sleep`, `connect_tcp`, `connect_unix`, with `Socket`), which gives the driver every async runtime service it uses, so it needs no tokio runtime. ([#25](https://github.com/riipandi/kiseri/pull/25), [#31](https://github.com/riipandi/kiseri/pull/31))
- Add `TokioRuntime` (feature `runtime-tokio`, on by default) and `SmolRuntime` (feature `runtime-smol`, on `async-io` and `async-net`). Any other runtime can implement the trait, and the conformance suite runs on both. ([#25](https://github.com/riipandi/kiseri/pull/25), [#31](https://github.com/riipandi/kiseri/pull/31))
- Add `PostgresDriverBuilder` (`runtime`, `max_size`, `wait_timeout`, `connect_timeout`, `tls`, `build`) to set the runtime, the pool, and the timeouts. ([#25](https://github.com/riipandi/kiseri/pull/25), [#31](https://github.com/riipandi/kiseri/pull/31))
- Add a bounded timeout, 5 seconds by default, to every wait for a connection and every connection attempt. ([#25](https://github.com/riipandi/kiseri/pull/25), [#31](https://github.com/riipandi/kiseri/pull/31))
- Add the `tls` feature (off by default). It takes a connector from `postgres-native-tls` or `tokio-postgres-rustls`, secures the cancel request as well, and leaves `sslmode` in the connection string in charge of how strict TLS is. ([#25](https://github.com/riipandi/kiseri/pull/25), [#31](https://github.com/riipandi/kiseri/pull/31))
- Add an advisory lock for migrations, polled with `pg_try_advisory_lock` so a waiting migrator cannot deadlock one that runs `create index concurrently`. A wait of an hour ends in `MigrationError::LockTimeout`. ([#12](https://github.com/riipandi/kiseri/pull/12), [#15](https://github.com/riipandi/kiseri/pull/15))
- Breaking: replace `PostgresDriver::from_pool(pool)` with `PostgresDriver::builder(url)`. The pool is Kiseri's own, on `deadpool`'s core and the `Runtime` trait, so no third-party pool type is part of the API and `deadpool-postgres` is gone. ([#25](https://github.com/riipandi/kiseri/pull/25), [#31](https://github.com/riipandi/kiseri/pull/31))
- Add `PostgresDriverBuilder::statement_cache_size`, a bounded cache of prepared statements for each connection (100 by default, `0` turns it off), so a repeated statement skips the prepare round trip. A statement the schema outgrew is prepared again. See [Postgres driver](/guide/drivers/official/postgres#prepared-statements). ([#39](https://github.com/riipandi/kiseri/pull/39))
- Add `PostgresDriverBuilder::health_check_after`, which sends an empty query to a pooled connection that sat idle for 30 seconds (the default) before handing it out, so a dead link costs one timeout and a new connection instead of a hung query. See [Postgres driver](/guide/drivers/official/postgres#idle-and-dead-connections). ([#39](https://github.com/riipandi/kiseri/pull/39))
- Change the connection string's `keepalives`, `keepalives_idle`, `keepalives_interval`, `keepalives_retries`, and `tcp_user_timeout` to take effect on both runtimes. They were parsed and ignored, and `SmolRuntime` set no keepalive. ([#39](https://github.com/riipandi/kiseri/pull/39))
- Breaking: add a third argument to `Runtime::connect_tcp`, a `TcpOptions` with the keepalive and user timeout settings of the connection string. A custom `Runtime` takes it and applies what it can. ([#39](https://github.com/riipandi/kiseri/pull/39))
- Change the background cleanup task (a rollback, a cancel) to have a 30 second deadline. A stalled connection is closed and never goes back to the pool. ([#23](https://github.com/riipandi/kiseri/pull/23), [#29](https://github.com/riipandi/kiseri/pull/29))

**Turso/libSQL**

- Add `kiseri-libsql`, a remote Turso Cloud driver. The name is reserved and there is no API yet. ([#2](https://github.com/riipandi/kiseri/pull/2))

</details>

## v0.0.0

_Dec 11, 2026_

Reserves the crate names on crates.io and the `kiseri` formula in the Homebrew tap. No API yet.

**Highlights**

- The workspace and the five crate names exist on crates.io, with no API.

**General**

- Add the workspace: `kiseri`, `kiseri-sqlite`, `kiseri-turso`, `kiseri-postgres`, and `kiseri-cli`, which builds the `kiseri` binary. No API yet. ([#1](https://github.com/riipandi/kiseri/pull/1))
