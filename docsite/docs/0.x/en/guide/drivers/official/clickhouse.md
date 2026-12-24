---
title: ClickHouse driver
description: Connect to ClickHouse over HTTP, choose an engine, insert many rows, and see how updates, nulls, settings, errors, and the migration lock work, and what ClickHouse cannot run.
---

# ClickHouse driver

`kiseri-clickhouse` runs Kiseri on ClickHouse, a database server for analytics. The crate has the ClickHouse dialect (the query compiler, the adapter, and the introspector) and a driver on the official `clickhouse` client, over HTTP. It runs on tokio.

ClickHouse stores columns, not rows, and it gives up some things the other databases have: transactions, unique keys, and quick updates of single rows. This page covers what Kiseri writes for it, what it refuses, and where the same query means something else.

## Install {#install}

```toml
[dependencies]
kiseri = "0.9"
kiseri-clickhouse = "0.9"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

The crate has these features:

- `driver` is on by default. It builds `ClickhouseDriver` and the client. With `default-features = false` the crate is the dialect alone: `ClickhouseDialect::compile_only()` compiles ClickHouse SQL.
- `json`, `uuid`, and `jiff` turn on the `kiseri` feature of the same name and make the driver send and read those values: see [Values](#values).

## Supported versions {#supported-versions}

CI runs ClickHouse 26.3 and 26.8, the two long-term support releases. An older server is untested, and so are ClickHouse Cloud, clusters, and replicated tables.

## Connect {#connect}

```rust
use kiseri::Kiseri;
use kiseri_clickhouse::{ClickhouseDialect, ClickhouseDriver};

let driver = ClickhouseDriver::connect("clickhouse://harry:hedwig@localhost:8123/hogwarts")?;
let db = Kiseri::new(ClickhouseDialect::new(driver));
```

| URL | Connects over | Default port |
| --- | --- | --- |
| `clickhouse://user:password@host:port/database` | Plain HTTP | 8123 |
| `clickhouses://user:password@host:port/database` | TLS, with the certificate checked against the Mozilla roots bundled in the crate | 8443 |

The port is the HTTP port, not 9000, which speaks ClickHouse's native protocol. Write special characters in the user name, password, or database percent-encoded. The URL takes no parameters: settings go through [the builder](#settings).

Over plain HTTP the password, the queries, and their results cross the network unencrypted, so use `clickhouse://` on a network you trust. The driver has no option for a certificate from a private authority.

Build the driver inside a tokio runtime. `connect` sends nothing, so a wrong host or password fails the first query.

Every statement is an HTTP request of its own. There is no pool to size and no session: a `set` or a temporary table from raw SQL is gone by the next statement.

## Settings {#settings}

`ClickhouseDriver::builder(url)` takes ClickHouse settings and sends them with every request:

```rust
let driver = ClickhouseDriver::builder("clickhouse://harry:hedwig@localhost:8123/hogwarts")
    .setting("max_execution_time", "30")
    .setting("max_result_rows", "100000")
    .build()?;
```

The driver sends six settings by default. Without them ClickHouse would store or return a value you did not ask for, with no error, or answer before a change is applied:

| Setting | With it |
| --- | --- |
| `join_use_nulls = 1` | A row that an outer join does not match reads as null, not as `0` or an empty string |
| `input_format_null_as_default = 0`, `insert_null_as_default = 0` | A null in a column that takes none is an error, not the default of the type |
| `cast_keep_nullable = 1` | A cast of a null is null |
| `mutations_sync = 1` | An update returns when the change is applied |
| `output_format_binary_write_json_as_string = 1` | A `JSON` column can be read |

`setting` with the same name replaces one, and `default_settings(false)` sends none. A user whose profile has `readonly = 1` needs `false`, because the server refuses every setting such a user sends (code 164).

## Create a table {#tables}

A table needs an engine, which has no builder. Write it with `modify_end`, after the columns:

```rust
use kiseri::sql;

db.schema()
    .create_table("owl_post")
    .add_column("id", "bigint")
    .add_column("sender", "varchar")
    .add_column("sent_at", "timestamp")
    .add_column("note", sql::raw("Nullable(String)"))
    .modify_end(sql::raw("engine = MergeTree order by (sender, sent_at)"))
    .execute()
    .await?;
```

```sql
create table "owl_post" ("id" bigint, "sender" varchar, "sent_at" DateTime64(6), "note" Nullable(String)) engine = MergeTree order by (sender, sent_at)
```

With no engine the server uses its default, `MergeTree`.

- **A column takes no null unless its type says so.** Elsewhere a column is nullable until you call `not_null()`. Here it is the reverse: write `sql::raw("Nullable(String)")` for a column that takes null.
- **A primary key is not unique.** It sets the order of the rows on disk. Two rows with the same key both stay.
- **A composite key goes in `modify_end`** too, as `primary key (house, name)`.
- **`uuid`, `json`, and `timestamp` become `UUID`, `JSON`, and `DateTime64(6)`.** ClickHouse's type names are case-sensitive, and its own `timestamp` keeps whole seconds. Any other name goes out as you wrote it: `bigint` and `varchar` work, and `int4`, `timestamptz`, and `jsonb` are unknown types there.
- **`not_null()` in `alter_table` fails on 26.3** with a syntax error (code 62), and works on 26.8. Leave it out: the column takes no null anyway.

## Insert many rows {#inserts}

ClickHouse wants few large inserts, not many small ones. An `insert` of plain values sends its rows as data beside the SQL, so one statement can carry any number of them:

```rust
use kiseri::Value;

let rows: Vec<Vec<(&str, Value)>> = (0..50_000)
    .map(|id| vec![("id", Value::I64(id)), ("sender", "Hedwig".into())])
    .collect();
let result = db.insert_into("owl_post").values(rows).execute_result().await?;
println!("{:?}", result.num_inserted_or_updated_rows);
```

```text
Some(50000)
```

Kiseri holds all the rows in memory, so split a very large load into several inserts.

Any other statement takes at most 1,000 parameters, and the driver refuses more before it sends anything. An `insert` whose values hold an expression, a `default`, or bytes counts as one of these. `async_insert` does not batch these inserts.

## Update and delete {#mutations}

`update_table` compiles to `alter table .. update`, which ClickHouse calls a mutation:

```rust
db.update_table("owl_post")
    .set("note", "Return to sender")
    .and_where("sender", "=", "Errol")
    .execute()
    .await?;
```

```sql
alter table "owl_post" update "note" = {p1:String} where "sender" = {p2:String}
```

- **An update is slow.** The server rewrites whole parts of the table for it. Fine for a correction now and then, wrong for a counter.
- **It returns once the change is applied.** Set `mutations_sync` to `0` to return at once and let the server work in the background.
- **A column of the sorting or primary key cannot be updated.** The server refuses it.
- **Neither reports a count.** `num_updated_rows` and `num_deleted_rows` are always 0, because the server does not say how many rows changed.
- **No condition means every row.** The compiler writes `where true`, which ClickHouse asks for.

## Queries that read differently {#queries}

**An alias hides a column of the same name.** In standard SQL a bare name in `where` is the column. ClickHouse takes the alias first, so this finds nothing and raises no error:

```rust
db.select_from("wizard")
    .select_expr(|eb| [eb.fn_().agg("lower", ["name"]).as_("name")])
    .and_where("name", "=", "Harry")
    .execute()
    .await?;
```

Name the table, `and_where("wizard.name", "=", "Harry")`, or pick another alias.

**Set operations drop duplicates, as elsewhere.** ClickHouse needs `distinct` spelled out, so `union`, `intersect`, and `except` write it. With an `order_by`, a `limit`, or an `offset` the compiler wraps the whole operation, because ClickHouse would apply a trailing `limit` to the last query only. The `order_by` can then name selected columns only:

```sql
select * from (select "name" from "wizard" union all select "name" from "house") order by "name" limit {p1:Int64}
```

**What has no builder is raw SQL:** `final`, `prewhere`, `array join`, and `settings`. A query's `modify_end` takes the last one, as in `sql::raw("settings max_threads = 1")`.

## What ClickHouse cannot run {#limits}

The compiler refuses what ClickHouse has no syntax for, with `Error::UnsupportedClause` from `compile()`:

| You write | What to do |
| --- | --- |
| `returning` | Choose the key in your code, a UUID for example, or read the row back |
| `on_conflict` and the other upsert forms, `merge_into` | Look at the `ReplacingMergeTree` engine |
| `unique()`, foreign keys, partial indexes | Check in your code: ClickHouse enforces none of them |
| `auto_increment()` and identity columns | Use `default_to(sql::raw("generateSnowflakeID()"))`, or a UUID |
| Row locks, lateral joins, `between symmetric`, JSON paths and operators | Read JSON with ClickHouse's own functions in raw SQL |
| More than one table, `order by`, or `limit` in an update or a delete | Put the condition in a subquery |
| `stored()` columns, temporary tables, a named primary key | No equivalent through the builders |

```text
ClickHouse cannot run `returning` on an insert
ClickHouse cannot run `unique`
ClickHouse cannot run an auto-incrementing column
```

A few forms reach the server and fail there: `default values`, a `check` or a generated column written on the column, `as not materialized`, and `create index`, which needs ClickHouse's own index types. Write those as raw SQL.

## No transactions {#transactions}

Starting a transaction fails before anything is sent, in the closure form and the manual one:

```text
ClickHouse cannot run a transaction
```

Kiseri does not run the closure without one, because a failure half way would then leave its writes behind with no warning. Run the statements on `db` directly, and put rows that belong together in one `insert`.

[Migrations](#migrations) and [seeds](/guide/cli/seeds) do run, each without a transaction. One that fails keeps what it already did.

## Values {#values}

| ClickHouse type | You get | Notes |
| --- | --- | --- |
| `Bool` | `Value::Bool` | |
| Integers up to 64 bits | `Value::I64` | A `UInt64` above `i64::MAX` is an error |
| `Float32`, `Float64` | `Value::F64` | |
| `Decimal`, integers of 128 bits and more, enums, `IPv4`, `IPv6` | `Value::Text` | |
| `String`, `FixedString` | `Value::Text`, or `Value::Bytes` when it is not UTF-8 | ClickHouse has no type for bytes. A `Vec<u8>` reads both |
| `UUID` | `Value::Uuid` | Needs the `uuid` feature |
| `Date`, `Time`, `DateTime`, `DateTime64` | The `jiff` variants | Needs the `jiff` feature. A `DateTime` is an instant, `Value::Timestamp` |
| `JSON`, `Array`, `Map`, `Tuple` | `Value::Json` | Needs the `json` feature |
| Any other type | An error that names the type | Cast the column in the query |

Values never become part of the SQL text. A placeholder names the type of its value, as in `{p1:Int64}`, and the value travels beside it.

## Errors {#errors}

`DatabaseError::code()` is ClickHouse's error number, such as `"60"` for a table that does not exist:

```text
database error: error 60: Unknown table expression identifier 'nowhere' in scope SELECT * FROM nowhere. (UNKNOWN_TABLE) (version 26.8.73.10 (official build))
```

A null in a column that takes none is a `NotNullViolation`, and a failed check is a `CheckViolation` with the constraint and the table. There is never a `UniqueViolation` or a `ForeignKeyViolation`. `as_any()` downcasts to `kiseri_clickhouse::ClickhouseError`.

The server prints the row's values in the message of a failed check, and the driver cuts them out. Other messages can still quote a value, so do not show a raw database error to your users.

## Cancellation and streaming {#cancellation}

When you drop a query's future or stream, `CancelQuery` and `KillSession` both close the request and send `kill query` for it. `IgnoreQuery` lets the statement finish. An update that has started goes on in the background whichever you choose. See [Cancellation](/guide/operations/cancellation).

A stream reads the reply as you pull it. ClickHouse can fail in the middle of a result it has begun to send: the stream then ends with the error, after the rows that came before it.

## Migrations and their lock {#migrations}

DDL does not roll back, so a migration that fails half way leaves its earlier statements applied. Keep each migration to one change.

ClickHouse has no lock a client can hold, so the migrator uses a table, `kiseri_migration_lock`: creating it works for one run at a time, and the run drops it at its end. **A run that is killed leaves the table behind.** The next run waits a minute, then fails with an error that names it. Check that no migration is still running, then drop it:

```sql
drop table kiseri_migration_lock
```

## The `kiseri` command {#cli}

The `kiseri` command takes `clickhouse://` and `clickhouses://` URLs. It warns when a `clickhouse://` URL sends a password to a host that is not local. `schema:generate` writes every ClickHouse column as `kiseri::Value`. See [Configuration](/guide/cli/configuration#the-database-url).
