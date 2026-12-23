---
title: DuckDB driver
description: Open a DuckDB file or an in-memory database, key a table from a sequence, and see how the one connection, transactions, errors, and values work, and what DuckDB cannot run.
---

# DuckDB driver

`kiseri-duckdb` runs Kiseri on DuckDB, an embedded, analytical database that runs inside your process, as SQLite does. The crate has the DuckDB dialect (the query compiler, the adapter, and the introspector) and a driver on the official `duckdb` crate. The driver keeps one connection on a thread of its own and needs no async runtime, so any executor works.

DuckDB reads the SQL that Kiseri writes by default, with `"` around identifiers and `$1` placeholders, so the compiler is the shared one. What differs is a list of things DuckDB cannot run, which the compiler refuses when the query compiles, and a few habits of the engine that the driver smooths over. This page covers both.

## Install {#install}

```toml
[dependencies]
kiseri = "0.8"
kiseri-duckdb = "0.8"
```

The crate has these features:

- `driver` is on by default. It builds `DuckdbDriver` and DuckDB itself, from C++ source. With `default-features = false` the crate is the dialect alone: `DuckdbDialect::compile_only()` compiles DuckDB SQL, and no C++ code is built.
- `json`, `uuid`, and `jiff` turn on the `kiseri` feature of the same name and make the driver bind and decode those values: see [Values](#values).

:::warning The build is slow and the binary is large
DuckDB compiles from source into your binary. The first build takes about three minutes on a cold cache, against about 18 seconds for the SQLite driver, and a small program grows to about 47 MB stripped, against about 2 MB with SQLite. A later build reuses the compiled engine until the dependencies change. The `duckdb` crate also pulls in `arrow` and its dependencies. If the dialect is all a crate needs, use `default-features = false`. The `kiseri` binary of a release leaves DuckDB out for the same reason: see [The `kiseri` command](#cli).
:::

## Supported versions {#supported-versions}

`kiseri-duckdb` pins `duckdb` at `=1.20001.0`, which bundles DuckDB 2.0.1, and that is the only version CI tests. The crate's version number encodes the engine's, so a minor bump of `duckdb` changes the engine, and Kiseri never takes one on its own. DuckDB 2.0 is a long-term support release, supported until at least October 2027. Kiseri does not support DuckDB 1.x. A database file that 2.0 creates cannot be read by 1.x. Cargo cannot stop another crate in your tree from asking for a different `duckdb`, so keep one.

## Open a database {#open}

`DuckdbDriver::open(path)` opens a file and creates it when it does not exist, and `DuckdbDriver::open_in_memory()` opens a private in-memory database that lives as long as the driver and its clones:

```rust
use kiseri::Kiseri;
use kiseri_duckdb::{DuckdbDialect, DuckdbDriver};

let file = DuckdbDriver::open("hogwarts.duckdb")?;
let db = Kiseri::new(DuckdbDialect::new(file));

let scratch = Kiseri::new(DuckdbDialect::new(DuckdbDriver::open_in_memory()?));
```

`DuckdbDriver::builder(path)` returns a `DuckdbDriverBuilder` for the rest of the settings, and `open(path)` is `builder(path).build()`:

| Method | Sets | Default |
| --- | --- | --- |
| `read_only(bool)` | Opens the file read-only. A write fails, and so does opening a file that another process holds for writing. An in-memory database cannot be read-only | Read and write |
| `threads(n)` | How many threads DuckDB uses to run one query | DuckDB's own choice |
| `max_memory(limit)` | How much memory DuckDB may use, written as DuckDB writes sizes: `"2GB"`, `"512MB"` | DuckDB's own choice |
| `acquire_timeout(duration)` | How long a caller waits for the connection before `Error::ConnectionBusy` | 5 seconds |

```rust
use std::time::Duration;

use kiseri::Kiseri;
use kiseri_duckdb::{DuckdbDialect, DuckdbDriver};

let driver = DuckdbDriver::builder("hogwarts.duckdb")
    .threads(2)
    .max_memory("1GB")
    .acquire_timeout(Duration::from_secs(2))
    .build()?;
let db = Kiseri::new(DuckdbDialect::new(driver));
```

`build()` fails when the file cannot be opened (a bad path, a file another process holds, a file that is not a DuckDB database), when a setting is invalid, and when this process already has the file open.

## One writer and one connection {#connection}

DuckDB allows one process to write a file at a time, and inside that process one engine instance per file. The driver follows from that:

- **One connection on a worker thread.** Every statement runs on it, in order. A second caller waits for the connection and gets `Error::ConnectionBusy` when the acquire timeout passes first. The connection is free again as soon as the value that holds it is dropped, including a query future cancelled in the middle. DuckDB still runs one query on several threads, so one connection uses every core for one statement.
- **A file opens once per process.** A second `open` of the same file fails with `Error::Driver` while the first driver, or a clone of it, is alive, because two engine instances on one file lose writes without an error. Clone the driver, or share the `Kiseri`, instead of opening again. `:memory:` databases are private and never conflict.
- **A second process cannot write the file.** DuckDB's file lock refuses it.

```text
driver error: this process already has that DuckDB file open; use the driver that holds it
```

The migrator takes no lock on DuckDB, because the one writer already serializes migrations in a process and the file lock refuses another process.

## Keys from a sequence {#sequence-key}

DuckDB has no `auto_increment`, `serial`, or `generated .. as identity`. A key comes from a sequence, and the column defaults to `nextval` of it. Kiseri has no builder for sequences, so `create sequence` is raw SQL, and `default_to` takes the `nextval` call:

```rust
use kiseri::sql;

sql::raw("create sequence wizard_id").execute(&db).await?;
db.schema()
    .create_table("wizard")
    .add_column_with("id", "bigint", |col| {
        col.primary_key().default_to(sql::raw("nextval('wizard_id')"))
    })
    .add_column_with("first_name", "varchar", |col| col.not_null())
    .add_column_with("last_name", "varchar", |col| col.not_null().unique())
    .execute()
    .await?;

let harry = db
    .insert_into("wizard")
    .values([("first_name", "Harry".into()), ("last_name", "Potter".into())])
    .returning(["id"])
    .execute_take_first_or_throw()
    .await?;
println!("{}", harry.get::<i64>("id")?);
```

```text
1
```

There is no `insert_id`: DuckDB has no last-insert-id, so `insert_id` is always `None`, and `returning` is how you read a key. The introspector reads a default that calls `nextval(..)` as an auto-incrementing column with no default value, so [`schema:generate`](/guide/cli/schema) and the typed layer treat it as a generated key.

A sequence is a schema object of its own, and it outlives its table. A migration that creates one needs a `down` that drops it, and `kiseri migration:fresh` drops the sequences of the current schema after the tables: see [Migrations](#migrations).

When you seed rows with fixed ids, start the sequence past them (`create sequence wizard_id start 100`), or the next insert takes an id that exists.

## What DuckDB cannot run {#limits}

The compiler writes the default SQL and refuses what DuckDB's parser rejects, with `Error::UnsupportedClause` from `compile()`, before any SQL leaves your process:

| You write | Why it is refused |
| --- | --- |
| `auto_increment()`, `generated_always_as_identity()`, `generated_by_default_as_identity()` | DuckDB has no such column forms: use a [sequence](#sequence-key) |
| `stored()` on a generated column | DuckDB has virtual generated columns only |
| `on_delete` and `on_update` with `cascade`, `set null`, or `set default` | DuckDB rejects them at parse time. `restrict` and `no action` are accepted |
| `insert or abort`, `or fail`, `or rollback` | DuckDB runs `or replace` and `or ignore` only |
| `for update`, `for share`, `for no key update`, `for key share`, `skip locked`, `no wait` | DuckDB has no row locks |
| `between symmetric`, `on conflict on constraint`, `deferrable`, a partial index | DuckDB has no syntax for them |
| `replace into`, `insert ignore`, `on duplicate key update`, `order by` and `limit` on `update` and `delete`, `modify_column`, `add_index`, `unsigned`, multi-table `update` and `delete` | These are MySQL forms |

```text
DuckDB cannot run an auto-incrementing column
DuckDB cannot run `insert or abort`, `insert or fail`, and `insert or rollback`
DuckDB cannot run a row lock (`for update`, `for share`, `skip locked`, ...)
DuckDB cannot run `cascade`, `set null`, and `set default` on a foreign key
```

A JSON reference is written in parentheses, `("profile"->'house') = $1`, because DuckDB binds `->` more loosely than `=` and rejects the bare form.

A savepoint and an isolation level are refused when the transaction asks for them, not at compile time. See [Transactions](#transactions).

`returning` and `on conflict` run. One difference to know: an `on conflict .. do update` whose `values` list holds the same key twice keeps the first row and raises no error, where Postgres fails the statement.

## Transactions {#transactions}

A transaction starts with `begin transaction`, and with `begin transaction read only` for the read-only access mode. DuckDB has two things Kiseri's other drivers do not need to work around.

**No savepoints and no isolation levels.** DuckDB has neither, and its parse error for `savepoint` aborts the open transaction. So `savepoint`, `rollback_to_savepoint`, and `release_savepoint` fail with `Error::UnsupportedClause` before any SQL, and a transaction that sets an isolation level fails the same way before it begins. The access mode works.

```text
this database cannot run a savepoint
this database cannot run an isolation level
```

**A failed statement aborts the transaction.** DuckDB 2.0.1 aborts the open transaction on any error (a duplicate key, a parse error, a refused write, an interrupt), and every later statement fails until the transaction ends. Worse, `commit` of an aborted transaction rolls back and reports success. The driver tracks the failure, so `commit` returns `Error::TransactionAborted` instead of lying, and `rollback` works and ends the transaction:

```rust
let trx = db.start_transaction().execute().await?;
let failed = trx
    .insert_into("wizard")
    .values([("first_name", "Lily".into()), ("last_name", "Potter".into())])
    .execute()
    .await;
assert!(failed.is_err());

// DuckDB refuses everything else until the transaction ends.
let next = trx.select_from("wizard").select_all().execute().await;
println!("{}", next.unwrap_err());

match trx.commit().await {
    Err(kiseri::Error::TransactionAborted) => println!("aborted"),
    other => println!("{other:?}"),
}
```

```text
database error: TransactionContext Error: Current transaction is aborted (please ROLLBACK)
aborted
```

A transaction closure that swallows the error and returns `Ok` also gets `TransactionAborted`, and the closure form rolls back by itself when it returns `Err`. A transaction you drop before it ends is rolled back. See [Transactions](/guide/transactions).

DDL is transactional on DuckDB: a `create table` or `alter table` inside a transaction rolls back with it, so a migration that fails leaves nothing behind.

## Values {#values}

DuckDB has many types, and `Value` has few. The driver reads each column by the type DuckDB gives it:

| DuckDB type | You get | Notes |
| --- | --- | --- |
| `BOOLEAN` | `Value::Bool` | |
| Integers of every width, signed and unsigned | `Value::I64` | A `UBIGINT`, `HUGEINT`, or `UHUGEINT` outside the range of `i64` fails with `Error::Decode` that names the column. A `sum` over integers is a `HUGEINT` and reads when it fits |
| `FLOAT`, `DOUBLE` | `Value::F64` | |
| `DECIMAL` | `Value::Text` | Every digit, as text, since `Value` has no decimal |
| `VARCHAR`, `ENUM` | `Value::Text` | |
| `UUID` | `Value::Text` | `get::<Uuid>` parses it (`uuid` feature) |
| `JSON` | `Value::Text` | `get::<serde_json::Value>` parses it (`json` feature) |
| `BLOB` | `Value::Bytes` | |
| `DATE`, `TIME`, `TIMESTAMP`, `TIMESTAMPTZ` | The `jiff` variants | Needs the `jiff` feature, and fails with a `Decode` error that says so without it. A `TIMESTAMPTZ` is an instant (`Timestamp`) and a `TIMESTAMP` a date-time. A date outside jiff's range, such as `infinity`, fails |
| `INTERVAL`, lists, arrays, structs, maps, unions | Fails with `Error::Decode` | Cast the column to `varchar` in the query |

A `Value::Json` and a `Value::Uuid` bind as text, and DuckDB casts the text to the column's type. A date, a time, and a date-time bind as DuckDB's own values with microsecond precision (a finer fraction is cut), and a timestamp binds as UTC text, so the session's time zone never changes it.

## Errors {#errors}

DuckDB's C API puts every constraint failure in one category, and the `duckdb` crate drops even that for a failed query, keeping only the message. So `DatabaseError::code()` is `None`, `constraint()` is `None`, and the driver reads the kind from the text of the message:

| Message | Kind |
| --- | --- |
| `Constraint Error: Duplicate key .. violates primary key constraint` or `.. violates unique constraint` | `UniqueViolation` |
| `Constraint Error: NOT NULL constraint failed: wizard."first_name"` | `NotNullViolation`, with the table from the message |
| `Constraint Error: CHECK constraint failed on table "wizard" ..` | `CheckViolation`, with the table |
| `Constraint Error: Violates foreign key constraint ..` | `ForeignKeyViolation` |
| `INTERRUPT Error: Interrupted!` | `Error::Cancelled` |
| Anything else | `Other` |

Tests pin the exact DuckDB 2.0.1 wording. A DuckDB upgrade that rewords a message reads as `Other` until the driver learns it.

DuckDB quotes the key of the failing row in a duplicate key and a foreign key message. The driver replaces the quoted key with `(key hidden)`, so a stored value never reaches a log line or an error page:

```text
database error: Constraint Error: Duplicate key (key hidden) violates unique constraint.
```

Other messages are DuckDB's own and can quote a value: a conversion error names the text it could not convert. Do not show a raw database error to your users.

## Cancellation and streaming {#cancellation}

When a query's future or stream is dropped in the middle, `CancelQuery` and `KillSession` both call DuckDB's `interrupt` until the statement stops, and keep the connection busy meanwhile (DuckDB has no session to kill). `IgnoreQuery` lets the statement finish. An interrupt inside a transaction aborts the transaction, like any other error. See [Cancellation](/guide/operations/cancellation).

A stream reads DuckDB's result a chunk at a time as you pull it, so a large result does not sit in memory whole.

## Guards in the driver {#guards}

- **One statement per text.** The `duckdb` crate runs every statement of a text, so a second statement would run unseen. The driver scans the text first, before anything reaches DuckDB, and fails with `Error::Driver` (`Multiple statements provided`) when it finds one after the first `;`. The scan knows `'`, `"`, and the backtick as quotes, `--` and `/* */` as comments, and nothing else. It does not understand a dollar-quoted string: a text that holds a `$tag$` opener refuses any `;` before the end, so `select $$a;b$$` is refused even though it is one statement. Write such a literal as a quoted string. A refused text never aborts an open transaction. Every statement Kiseri compiles is one statement, so only `sql::raw` can hit the guard.
- **Extensions are off.** The driver turns off DuckDB's extension autoinstall and autoload, so a query never downloads or loads an extension and never reaches the network. The `json` extension and the core functions are built in.
- **A statement that returns a single column named `Count` reads as a count.** DuckDB answers an `insert`, an `update`, a `delete`, and DDL with one `BIGINT` column called `Count`, and the driver reads its value as the number of rows changed. A raw statement that selects one column called `Count` looks the same, so the driver reports a count with no rows for it. A `select` built with the builders keeps its rows even then. Alias the column to something else in a raw statement.

## Migrations {#migrations}

Migrations run in a transaction, as on Postgres: DDL is transactional on DuckDB, so a migration that fails half way leaves nothing behind. Sequences are the one thing to watch. A migration that `create sequence`s a key needs a `down` that drops the table and then the sequence, or the next `up` fails because the sequence exists.

`kiseri migration:fresh` drops the views, then the tables in passes (DuckDB drops one object per statement and refuses a table that another table's foreign key names, even with `cascade`), then the sequences of the current schema, so it can run again and again. Postgres leaves its sequences, and DuckDB cannot, because a key's default names one.

## The `kiseri` command {#cli}

`kiseri-cli` reaches DuckDB behind its `duckdb` feature, which is **off by default**. The release archives, the Homebrew formula, and the Docker image leave it out, because the engine adds minutes to the build and tens of megabytes to the binary. Build your own with it:

```sh
cargo install kiseri-cli --features duckdb
```

The URL forms are the SQLite ones, with `duckdb:` as the scheme: `duckdb:hogwarts.duckdb`, `duckdb://hogwarts.duckdb`, `duckdb:///var/lib/hogwarts.duckdb`, and `duckdb::memory:`. A relative path resolves against the config directory. See [Configuration](/guide/cli/configuration#the-database-url).

- `database:create` opens the file through the driver, because an empty file is no DuckDB database, and fails when the file exists.
- `database:drop` removes the file and its `.wal`, after it reads the magic `DUCK` in the file header, so a wrong path never deletes another file. It **leaves a `<file>.tmp` directory** where DuckDB spills big sorts and joins, if one exists. Remove it by hand.
- `migration:fresh` drops the sequences too: see [Migrations](#migrations).
- `schema:generate` writes every DuckDB column as `kiseri::Value`.

## Known limits {#known-limits}

- **One file, one process, one connection.** There is no pool, and no way to write the same file from two processes.
- **No savepoints, no isolation levels, no auto-increment, no row locks.** The compiler or the transaction refuses them: see [What DuckDB cannot run](#limits).
- **The error kind comes from the message text.** `code()` is `None`.
- **No Arrow, no Appender, and no extensions** in Kiseri's API. Only the core functions and `json` are built in: `parquet`, `httpfs`, and the other extensions are not available.
- **The build is heavy:** about three minutes cold, and a large binary.
- **Windows is not tested.**
