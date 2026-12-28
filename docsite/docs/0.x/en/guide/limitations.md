---
title: Limitations
description: What Kiseri does not do yet, and the trade-offs it makes on purpose.
---

# Limitations

This page lists what Kiseri cannot do today, so you can decide before you depend on it. Some items are planned (see the [roadmap](/guide/roadmap)), and some are trade-offs Kiseri makes on purpose.

## Release status

- **Kiseri is below 1.0.** There is no backward compatibility before 1.0: a minor release can rename or remove part of the API, with no deprecated alias to ease the move. Patch releases do not break your code. Read the [release notes](/releases) before you move to the next minor. [Installation](/guide/installation#add-the-library) shows how to add it.
- **A `git` dependency does not work.** The repository uses SHA-256 object IDs, and Cargo can fetch only SHA-1 repositories, so to try `main` you depend on a clone by path.
- **Rust 1.90 or later** is required.

## Supported database versions

| Database | Minimum version | What CI tests | Why |
| --- | --- | --- | --- |
| PostgreSQL | 17 | 17, 18, and 19 | `merge_into` with `returning`, `when_not_matched_by_source`, and `merge_action()` need 17. See [Postgres versions](/guide/drivers/official/postgres#supported-versions) |
| SQLite | None set. The driver bundles 3.55.0 | 3.55.0, the bundled build | `rusqlite` builds SQLite into your binary, so the system library does not matter. A few clauses need a newer SQLite if you compile with another driver. See [SQLite versions](/guide/drivers/official/sqlite#supported-versions) |
| Turso | None set | `turso` 0.9.0-pre.10, an exact pin | See [Turso](/guide/drivers/official/turso#supported-versions) |
| libSQL | None set | `libsql` 0.10.0, an exact pin, tested against `libsql-server` | See [libSQL](/guide/drivers/official/libsql#supported-versions) |
| MySQL | 8.4 | 8.4 and 9.7 | MySQL 8.0 reached end of life on 30 April 2026. See [MySQL](/guide/drivers/official/mysql#supported-versions) |
| MariaDB | 10.11 | 10.11, 11.4, and 11.8 | MariaDB 10.6 reached end of life on 6 July 2026. See [MariaDB](/guide/drivers/official/mariadb#supported-versions) |
| DuckDB | 2.0 | `duckdb` 1.20001.0, an exact pin that bundles DuckDB 2.0.1 | The crate's version encodes the engine's, so the pin is the engine. DuckDB 2.0 is a long-term support release. See [DuckDB](/guide/drivers/official/duckdb#supported-versions) |
| SQL Server | 2022 | 2022 and 2025, in Linux containers | 2019 has no `is distinct from`, `greatest`, `least`, or `json_object`, and its mainstream support ended in February 2025. See [SQL Server](/guide/drivers/official/mssql#supported-versions) |
| ClickHouse | 26.3 | 26.3 and 26.8, the long-term support releases | Older servers, ClickHouse Cloud, and clusters are untested. See [ClickHouse](/guide/drivers/official/clickhouse#supported-versions) |

A version below the minimum is unsupported and untested. The builder still writes the same SQL, and an older server refuses what it does not know when the query runs.

## Databases

- **SQLite, PostgreSQL, Turso, libSQL, MySQL, MariaDB, DuckDB, SQL Server, and ClickHouse only.** [Neon](/guide/drivers/official/neon) runs on the Postgres driver, over TCP only.
- **One SQLite connection.** The SQLite driver keeps one connection on its own thread. A second caller waits for it and gets `Error::ConnectionBusy` after the acquire timeout. See [SQLite driver](/guide/drivers/official/sqlite#one-connection-on-its-own-thread). The DuckDB driver works the same way, and also opens a file once per process: see [DuckDB driver](/guide/drivers/official/duckdb#connection).
- **Turso is a beta engine.** `kiseri-turso` pins `turso` to an exact pre-release, so a Turso release can change behavior without a Kiseri release. Its encryption and sync are experimental upstream too, and the sync tests run against a local server, never Turso Cloud. See [Turso driver](/guide/drivers/official/turso#known-limits).
- **libSQL has no TLS built in.** `kiseri-libsql` opens `http://` URLs. For `https://` or Turso Cloud, you pass in a connector of your own with `LibsqlDriver::with_database`. See [libSQL driver](/guide/drivers/official/libsql#tls-and-turso-cloud).
- **Turso and libSQL report no result codes.** `DatabaseError::code()` is `None`, and the kind of a constraint failure is read from the message.
- **A Postgres pooler in transaction mode cannot migrate.** The migrator needs a direct connection, and session state is lost between transactions. After another session replaces a column, `select *` through the pooler can return the new values under the old name, so name the columns. See [Behind a transaction pooler](/guide/drivers/official/postgres#transaction-pooler).
- **Some Postgres types do not decode.** A column whose type `Value` cannot hold, such as an array, an interval, or a network address, fails the row with `Error::Decode`. Text does not bind to a `numeric` column. Cast such a column to `text` in the query, or leave it out. See [Decoding values](/guide/drivers/official/postgres#decoding-values), and the [roadmap](/guide/roadmap#not-scheduled-yet) for wider coverage.

## Query builder

- **Compile-time checks are opt-in and partial.** A table and a column written as strings are unchecked: a typo is an error from the database when the query runs. A struct with `#[derive(Table)]` (or one that `kiseri schema:generate` writes) gives handles that check a filter's value type and the two sides of a join. Nothing checks the columns you select: the result type is the struct you choose, and a column you leave out fails when the row is read. See [Typed queries](/guide/typed-queries).
- **A handle names a table, never an alias.** A query that aliases a table writes its columns as strings. The write statements take a handle or a name, not an aliased expression.
- **The typed filter knows a fixed list of column types.** The integers, `f64`, `bool`, `String`, `Vec<u8>`, `Value`, and with the features `serde_json::Value`, `uuid::Uuid`, and the `jiff` types, each with `Option`. A field of another type needs `try_from`, or the column is filtered as a string. `having`, `case`, and the `merge` branches take a handle but do not check the value.
- **A clause SQLite cannot run is an error.** Lateral joins, `between symmetric`, `delete ... using`, `within group`, a table wildcard argument (`count("wizard".*)`), `intersect all`, `except all`, a parenthesized operand of a set operation, `distinct_on`, row locks, `merge_into`, and `on_conflict` on a constraint have no SQLite syntax, and `insert or ..`, `replace into`, and a JSON path string (`ArrowPath`, `ArrowTextPath`) have no Postgres syntax, so `compile()` returns `Error::UnsupportedClause` instead of sending SQL that the database would reject. The query builder has them for Postgres only. See [Joins](/guide/query-builder/joins#joins), [Functions, aggregates, and case](/guide/query-builder/expressions#functions-aggregates-and-case), [Set operations](/guide/query-builder/select#set-operations), [Upserts](/guide/query-builder/writes#upserts), [Distinct on and row locks](/guide/query-builder/select#distinct-on-and-row-locks), and [JSON columns](/guide/query-builder/expressions#json-columns).
- **A raw statement has no template tag.** [`sql::raw(..).execute(&db)`](/guide/query-builder/raw-sql#run-a-statement) runs a whole hand-written statement, but there is no `sql` template tag yet, so a statement that binds values puts them between pieces with `sql::join`.
- **A common table expression holds a select.** An insert, update, or delete inside a `with` is not built yet. See [Common table expressions](/guide/query-builder/select#common-table-expressions).
- **`merge_into` is narrower than Kysely's.** It has no `then_update` or `then_insert` that take a builder, no `modifyEnd`, and no SQL Server clauses. `then_update_set` and `then_insert_values` take a closure instead of an object. See [Merge into](/guide/query-builder/writes#merge-into).
- **Row locks have no `of` list.** `for_update` and its siblings lock every table in the query. See [Distinct on and row locks](/guide/query-builder/select#distinct-on-and-row-locks).
- **JSON paths have no standalone form.** `ref_json` reads a column, and there is no builder for a bare path such as the argument of `json_set`. The path forms (`ArrowPath`, `ArrowTextPath`) run on SQLite only. See [JSON columns](/guide/query-builder/expressions#json-columns).
- **Plugins are synchronous, and four ship.** `WithSchema`, `CamelCase`, `ParseJsonResults` (feature `json`), and `DeduplicateJoins`; there is no `HandleEmptyInLists` (the compiler already writes `1 = 0` and `1 = 1`), `ImmediateValue`, or `SafeNullComparison`. `ParseJsonResults` has no options, `CamelCase` has no override for its two mappers, and nothing checks that a plugin returns the same kind of root node it was given. See [Plugins](/guide/plugins).

## Schema builders

- **No builders for views, schemas, custom types, or comments.** The builders cover tables and indexes. Run that SQL as a [raw statement](/guide/query-builder/raw-sql#run-a-statement), write it in a [SQL migration](/guide/migrations/sql) file, or run it with [`kiseri sql`](/guide/cli/sql). The [roadmap](/guide/roadmap#not-scheduled-yet) lists it as not scheduled.

## Postgres driver

- **A schema change can fail one query inside a transaction.** Each connection caches its prepared statements. Outside a transaction a statement the schema outgrew (a `select *` after `add column`) is prepared again and run once more; inside one the server aborts the transaction, and the next run prepares afresh. See [Prepared statements](/guide/drivers/official/postgres#prepared-statements).
- **A connection that dies while idle costs one timeout.** A connection idle for 30 seconds is tested with an empty query before the pool hands it out, and a dead one is replaced after the connect timeout. A connection that dies between two queries of a busy pool is found by the query, or by the TCP keepalive of the connection string. See [Idle and dead connections](/guide/drivers/official/postgres#idle-and-dead-connections).
- **`SmolRuntime` runs each background task on its own thread.** The number of threads is bounded by the pool size, which is fine for an application, not for thousands of connections.
- **TLS needs `sslmode=require` to be strict.** The default `prefer` falls back to plain text when the server does not offer TLS. See [Postgres driver](/guide/drivers/official/postgres#tls).

## MySQL driver {#mysql-driver}

- **MySQL cannot run some clauses, and the compiler says so.** `returning` on insert, update, and delete, `on conflict`, `full join`, `filter (where ..)`, a `materialized` common table expression, `update .. from`, `deferrable`, `if not exists` on `create index`, `if exists` on `drop index`, a partial index, a `with` before `insert`, the row locks `for no key update` and `for key share`, and an `offset` with no `limit` return `Error::UnsupportedClause` from `compile()`. MySQL has its own forms for some of them: see [Insert, update, delete, and merge](/guide/query-builder/writes#mysql-writes).
- **A `cast` takes MySQL's type names.** Kiseri passes the type through, as Kysely does, except that `text` is written as `char`. MySQL's `cast` takes `signed` (or `signed integer`), `unsigned`, `decimal`, `char`, `nchar`, `binary`, `date`, `datetime`, `time`, `year`, `json`, `double`, `float`, and `real`. A `cast` to `integer`, `bigint`, `varchar(n)`, `numeric`, `boolean`, or `timestamp` is an error from the server.
- **`nulls_not_distinct` reaches the server.** The compiler writes it on an index, and MySQL rejects the statement.
- **A migration is not atomic.** MySQL commits each DDL statement at once, so a migration that fails halfway leaves its earlier statements applied and no row in the migration table. See [Migrations on MySQL](/guide/migrations#databases-that-cannot-roll-back-ddl).
- **The driver runs on tokio only,** because `mysql_async` panics on any other executor, and it must be built inside a tokio runtime.
- **A statement MySQL cannot prepare is an error.** A compiled query goes over the binary protocol, so `lock tables` and its like fail. The driver sends `begin`, `commit`, `rollback`, and savepoints as text, which is how MySQL takes them. Caller SQL on that path must be exactly one of those statements; a second statement is refused.
- **A stalled stream loses its connection.** A consumer that waits longer than the server's `net_write_timeout` (60 seconds by default) between two chunks is disconnected.
- **`insert_id` is the first id of a multi-row insert,** which is what MySQL reports. SQLite reports the last.
- **Some MySQL data types are not on the builders' list.** `tinyint`, `mediumint`, `longtext`, and `enum` go in as `sql::raw("tinyint")`. For an unsigned integer, keep the base type and call `unsigned()` on the column. See [Tables](/guide/schema/tables#mysql-columns).

## MariaDB driver {#mariadb-driver}

- **MariaDB cannot run some clauses, and the compiler says so.** A lateral join, the JSON operators `->` and `->>`, `for share`, and `returning` on an update return `Error::UnsupportedClause` from `compile()`, on top of what MySQL refuses, except that `returning` on insert and delete, `if not exists` on `create index`, and `if exists` on `drop index` run. See [MariaDB](/guide/drivers/official/mariadb#limits).
- **`for update of` and an alias on `delete` reach the server.** MariaDB rejects both with error 1064.
- **A `json` column is `longtext`.** It decodes to `Value::Text`, not `Value::Json`, and an invalid document is error 4025.
- **No functional indexes.** An index on an expression fails at the server.
- **`explain` formats and options reach the server.** The compiler refuses only what SQLite lacks, a `format`. MariaDB rejects `ExplainFormat::Tree` and the `analyze` option on `explain`; it runs `analyze` as a statement of its own (`analyze select ..`), and `explain extended` works. Postgres rejects `Tree` and `Traditional`, and MySQL rejects `Text`, `Xml`, and `Yaml`. See [Explain a query](/guide/query-builder/raw-sql#explain-and-modify-end).
- **A duplicate key names no table.** `DatabaseError::table()` is `None` for error 1062 on MariaDB. A failed check is error 4025, and it is a `CheckViolation` as on MySQL.

## DuckDB driver {#duckdb-driver}

- **The build is slow and the binary is large.** DuckDB compiles from C++ source: about three minutes on a cold cache, and about 47 MB stripped for a small program. The dialect alone (`default-features = false`) builds none of it. See [DuckDB driver](/guide/drivers/official/duckdb#install).
- **DuckDB cannot run some clauses, and the compiler says so.** Auto-increment and identity columns, `stored` generated columns, `cascade`, `set null`, and `set default` foreign-key actions, `insert or abort`, `or fail`, and `or rollback`, row locks, and the MySQL write forms return `Error::UnsupportedClause` from `compile()`. A key comes from a sequence. See [DuckDB driver](/guide/drivers/official/duckdb#limits).
- **No savepoints and no isolation levels.** A transaction that asks for either fails with `Error::UnsupportedClause` before any SQL is sent.
- **A failed statement aborts the transaction.** Every later statement fails until `rollback`, and `commit` returns `Error::TransactionAborted`. See [Transactions](/guide/drivers/official/duckdb#transactions).
- **One writer.** A file opens once per process, and another process cannot write it. A second `open` of the same file fails.
- **There is no `insert_id`,** so read a key with `returning`.
- **The error kind comes from the message text.** `DatabaseError::code()` is `None`, and a DuckDB upgrade that rewords a message reads as `Other`.
- **A text with a `$tag$` opener refuses any `;`.** The one-statement guard does not understand dollar-quoted strings, so `select $$a;b$$` is refused. A raw statement that selects a single column named `Count` reads as a row count.
- **A `HUGEINT` outside `i64`, an `INTERVAL`, a list, a struct, and a map do not decode.** Cast the column to `varchar` in the query.
- **Extensions are off.** Only the core functions and `json` are built in.

## SQL Server driver {#mssql-driver}

- **SQL Server 2022 and 2025 only,** and SQL logins only. There is no Windows, Kerberos, NTLM, or Entra authentication. See [SQL Server](/guide/drivers/official/mssql#supported-versions).
- **SQL Server cannot run some clauses, and the compiler says so.** `on conflict` and its relatives (`insert ignore`, `on duplicate key update`, `replace into`), row locks, `materialized`, `lateral` joins, `filter (where ..)`, `distinct on`, `between symmetric`, `intersect all` and `except all`, `deferrable`, `unsigned`, identity and stored generated columns from the builders, JSON path operators, `explain` formats, `order by` and `limit` on `update` and `delete`, `modify column`, and `if not exists` on `create table` and `create index` return `Error::UnsupportedClause` from `compile()`. See [SQL Server driver](/guide/drivers/official/mssql#limits).
- **A table with an enabled trigger rejects `returning`.** The compiler writes `output`, and the server answers with error 334. Run the statement without `returning` and read the keys in a second query.
- **A `limit` with no `order by` is unordered,** and `limit(0)` is the server's error 10744. A set operation or a `select distinct` with a limit and no `order by` is ordered by its first column. See [Pagination needs an order](/guide/drivers/official/mssql#pagination).
- **Some `alter table` forms reach the server.** `set` and `drop` of `not null` and `default`, `rename column`, and `rename to` have no T-SQL syntax, and the server answers with a syntax error. `drop column` fails on a column with a default constraint.
- **The builders have no `top`, `fetch`, table hints, or `output .. into`.** The `limit`, `offset`, and `returning` builders write the T-SQL forms.
- **`insert_id` is always `None`.** Read a generated key with `returning`.
- **The driver runs on tokio only,** because `tiberius` needs it, and it must be built inside a tokio runtime.
- **The TLS library is C code.** `rustls` on `aws-lc-rs` compiles `aws-lc-sys`, so the build needs a C compiler. The other drivers' TLS has no such step.
- **`KILL` needs `ALTER ANY CONNECTION`.** A dropped query is stopped by `KILL` from a second connection. A login without the permission still has its connection closed, and the statement runs until the server notices.
- **A pooled connection keeps what raw SQL sets on it.** `tiberius` cannot reset a connection, so a `set`, a temporary table, or an application lock from raw SQL stays on it.
- **A raw statement may hold a second statement.** SQL Server runs it, because T-SQL separates statements by keyword too, and no scan of the text is exact. Raw SQL takes trusted text only.
- **`encrypt=strict` is not tested** against a server that forces TDS 8.
- **A migration lock is per database.** Two migration tables in one database share one lock.

## ClickHouse driver {#clickhouse-driver}

- **No transactions.** Starting one is an error. A migration or a seed that fails keeps what it already did. See [No transactions](/guide/drivers/official/clickhouse#transactions).
- **ClickHouse cannot run some clauses, and the compiler says so.** `returning`, every upsert form, `merge_into`, `unique`, foreign keys, auto-increment and identity columns, row locks, `lateral` joins, and JSON paths return `Error::UnsupportedClause` from `compile()`. See [What ClickHouse cannot run](/guide/drivers/official/clickhouse#limits).
- **An update or a delete reports no count,** and `insert_id` is always `None`.
- **A primary key is not unique,** and a column takes no null unless its type is `Nullable(..)`.
- **A statement takes at most 1,000 parameters.** An `insert` of plain values has no such limit.
- **A killed migration leaves its lock,** the table `kiseri_migration_lock`, which you drop by hand. See [Migrations and their lock](/guide/drivers/official/clickhouse#migrations).
- **Engines, `final`, `prewhere`, and `array join` have no builder.** Write them as raw SQL.
- **The driver runs on tokio only,** over HTTP, and TLS trusts the bundled Mozilla roots only.
- **ClickHouse Cloud, clusters, and replicated tables are untested,** and so is `clickhouses://` against a real TLS server.

## Migrations and the CLI

- **The CLI runs on tokio.** The library does not need it, the `kiseri` binary does.
- **The `kiseri` binary of a release has no DuckDB.** The `duckdb` feature of `kiseri-cli` is off by default and the release archives and the Docker image leave it out. Build your own with `--features duckdb`. See [DuckDB driver](/guide/drivers/official/duckdb#cli).
- **Rust migrations and Rust seeds need your own binary.** The `kiseri` binary cannot load Rust code, so a folder with an `.rs` file hands the command to `[migrations] runner`, a binary of yours that calls `kiseri_cli::run`. See [Seeds](/guide/cli/seeds#rust-seeds).
- **The CLI trusts the bundled roots, and a private authority only through `sslrootcert`.** `require_ssl=true` for MySQL and MariaDB, and `sslmode=verify-ca` or `verify-full` for Postgres, trust the certificates of `webpki-roots`, not your system's store. A server signed by a private authority needs `sslrootcert=<path>`, the PEM file of its root certificate. MySQL and MariaDB have no `verify-ca`: the host name must match, because `verify_identity=false` does not skip it with the locked `mysql_async`. See [MySQL driver](/guide/drivers/official/mysql#tls) and [Postgres over TLS](/guide/cli/configuration#postgres-over-tls).
- **The CLI's Postgres default does not check the certificate.** With no `sslmode`, the CLI uses `prefer`: TLS when the server offers it, plain text when it does not, and no certificate check either way. `sslmode=require` also skips the check, and `verify-ca` and `verify-full` are the strict modes. `allow` is refused. See [Postgres over TLS](/guide/cli/configuration#postgres-over-tls).
- **The runner is untested on Windows.** It has run on macOS and Linux only.
- **libSQL over TLS is not accepted.** The CLI reaches a libSQL server over `http://` and refuses `libsql://` and `https://` URLs, because it carries no TLS connector yet. Turso files and `http://` servers work. See [Known limits](/guide/cli#known-limits).
- **`schema:generate` maps SQLite and Postgres only.** Every MySQL, MariaDB, DuckDB, SQL Server, and ClickHouse column becomes `kiseri::Value`. It writes the `json`, `uuid`, and `jiff` types whatever your features are, so the file needs the features its header lists. A Postgres enum, array, or `interval` column becomes `kiseri::Value`, which a row cannot hold yet, and a computed column is written as a column with a default. See [Schema commands](/guide/cli/schema).
