---
title: SQL Server driver
description: Connect to SQL Server with a URL or an ADO string, set the pool and TLS, and see how pagination, output, transactions, errors, and cancellation work, and what SQL Server cannot run.
---

# SQL Server driver

`kiseri-mssql` runs Kiseri on Microsoft SQL Server. It has the SQL Server dialect (the query compiler, the adapter, and the introspector) and a driver on `tiberius`, with a pool of connections of its own. The driver runs on tokio.

SQL Server speaks T-SQL, which writes a few things differently from the other databases: `limit` is `offset .. rows fetch next .. rows only`, `returning` is `output`, and identifiers go in `[` and `]`. The compiler writes these for you, so the builders keep one API across databases. What T-SQL has no syntax for, the compiler refuses when the query compiles. This page covers both.

## Install {#install}

```toml
[dependencies]
kiseri = "0.9"
kiseri-mssql = "0.9"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

`tiberius` needs a tokio runtime, so build the driver inside one and use it there. The crate has these features:

- `driver` is on by default. It builds `MssqlDriver` and the libraries it wraps. With `default-features = false` the crate is the dialect alone: `MssqlDialect::compile_only()` compiles SQL Server SQL, and no client and no C code are built.
- `json`, `uuid`, and `jiff` turn on the feature of `kiseri` that has the same name and make the driver bind and decode those values: see [Values](#values).

:::tip TLS compiles a C library
The driver's TLS is `rustls` on `aws-lc-rs`, so the first build compiles `aws-lc-sys` from C and needs a C compiler. It needs no OpenSSL and no system TLS library. The other Kiseri drivers use `ring`, which has no such build step. If a program links both `kiseri-mysql` with `tls` and `kiseri-mssql`, the MySQL driver installs `ring` as the process-wide `rustls` provider when none is installed: see [MySQL TLS](/guide/drivers/official/mysql#tls).
:::

## Supported versions {#supported-versions}

Kiseri supports SQL Server 2022 and 2025, and CI runs its SQL Server suite on both, in Linux containers. Azure SQL Database may work and is not tested. SQL Server 2019 and Azure SQL Edge are not supported. The versions are in the [table of supported versions](/guide/limitations#supported-database-versions).

SQL Server 2019 is the version most likely to be in use, so here is what breaks on it. The compiler writes `is distinct from`, `greatest`, `least`, and `json_object` as the other databases do, and 2019 has none of them: each fails on the server with a syntax or name error. Mainstream support for 2019 ended at the end of February 2025.

Only SQL logins are supported. Windows, Kerberos, NTLM, and Microsoft Entra authentication are not.

## Connect {#connect}

`MssqlDriver::connect(url)` builds a pool from a `mssql://` URL or an ADO string. Call it inside a tokio runtime:

```rust
use kiseri::Kiseri;
use kiseri_mssql::{MssqlDialect, MssqlDriver};

let driver = MssqlDriver::connect("mssql://harry:Expecto-Patronum1@db.example.com:1433/hogwarts")?;
let db = Kiseri::new(MssqlDialect::new(driver));
```

An ADO string works too, in the form `tiberius` reads. Both forms below reach the same server:

```rust
use kiseri::Kiseri;
use kiseri_mssql::{MssqlDialect, MssqlDriver};

let driver = MssqlDriver::connect(
    "server=tcp:db.example.com,1433;user id=harry;password=Expecto-Patronum1;database=hogwarts",
)?;
let db = Kiseri::new(MssqlDialect::new(driver));
```

In a URL, percent-encode special characters in the user name, the password, and the database name. The port is 1433 when the URL has none. The URL reads three parameters, and an unknown one is refused, not ignored, because a misspelled `encrypt` must not turn encryption off by accident:

| Parameter | Values | Default |
| --- | --- | --- |
| `encrypt` | `true`, `false`, or `strict` | `true`: see [TLS](#tls) |
| `trust_server_certificate` | `true` or `false` | `false` |
| `application_name` | A name the server shows as `program_name` in `sys.dm_exec_sessions` | None |

Two things to know about `connect`:

- **It is lazy.** The pool opens connections on first use, so a wrong host or password fails the first query, not this call. An unreachable host is an `Error::Driver`.
- **A statement has no time limit of its own.** `tiberius` has a 30 second command timeout, and the driver turns it off: a statement runs until it ends or you cancel it. Put a `tokio::time::timeout` around a query you want bounded, and see [Cancellation](#cancellation).

An error and the builder's `Debug` output never contain the connection string, so the password stays out of logs.

## The pool {#pool}

`MssqlDriver::builder(url)` returns a `MssqlDriverBuilder`. `connect(url)` is the same as `builder(url).build()`.

| Method | Sets | Default |
| --- | --- | --- |
| `max_size(n)` | The most connections the pool holds open. At least one | Two per logical CPU |
| `wait_timeout(duration)` | How long a query waits for a free connection before it fails with `Error::ConnectionBusy` | 5 seconds |

`build()` returns `Error::Driver` when the connection string does not parse, no tokio runtime is running, or `max_size` is zero. A wait always has a limit: there is no way to wait for ever.

```rust
use std::time::Duration;

use kiseri::Kiseri;
use kiseri_mssql::{MssqlDialect, MssqlDriver};

let driver = MssqlDriver::builder("mssql://harry:Expecto-Patronum1@db.example.com:1433/hogwarts")
    .max_size(16)
    .wait_timeout(Duration::from_secs(2))
    .build()?;
let db = Kiseri::new(MssqlDialect::new(driver));
```

A connection takes at most 5 seconds to open, and a connection that sat idle for 30 seconds is tested with `select 1` before the pool hands it out, so a link that died quietly costs one test and not a hung query. The driver keeps no prepared statements: each query goes through `sp_executesql`, and the server caches its plan by text.

The builder has no TLS method. `tiberius` panics when a trusted certificate and a CA bundle are both set, so TLS is set by the connection string alone.

## TLS {#tls}

TLS is required by default. The server's certificate must check out against the operating system's trusted roots, and the host name must match it.

SQL Server makes a self-signed certificate for itself when you install it, and the system does not trust that. A connection to such a server fails with a certificate error until you tell the driver to accept it, with `trust_server_certificate=true` in the URL or `TrustServerCertificate=true` in an ADO string:

```rust
use kiseri::Kiseri;
use kiseri_mssql::{MssqlDialect, MssqlDriver};

let driver = MssqlDriver::connect(
    "mssql://harry:Expecto-Patronum1@localhost:1433/hogwarts?trust_server_certificate=true",
)?;
let db = Kiseri::new(MssqlDialect::new(driver));
```

That turns certificate checking off, so nothing proves who answered, and a machine in the middle can read and change the traffic. Use it on a network you control, such as a container on your own machine, and not across the internet. For a server with a certificate from a private authority, add the authority's root to the operating system's trusted roots.

| URL | What happens |
| --- | --- |
| No `encrypt`, or `encrypt=true` | The whole connection is encrypted, and the certificate is checked |
| `trust_server_certificate=true` | The connection is encrypted, and any certificate is accepted |
| `encrypt=false` | Only the login is encrypted. The queries and the results cross the network in the clear |
| `encrypt=strict` | Accepted and passed to `tiberius`, and not tested against a server that forces TDS 8 |

## Pagination needs an order {#pagination}

T-SQL has no `limit`. It has `offset n rows fetch next m rows only`, and only after an `order by`. The compiler writes that form for `limit` and `offset`, so the builder code does not change:

```rust
let query = db
    .select_from("wizard")
    .select(["first_name"])
    .order_by("last_name")
    .limit(10)
    .offset(20)
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
select [first_name] from [wizard] order by [last_name] offset @P1 rows fetch next @P2 rows only
[I64(20), I64(10)]
```

Three rules follow from the syntax:

- **A `limit` with no `offset` writes `offset 0 rows`.** The `offset` is part of the form.
- **A query with no `order by` gets one that orders nothing.** `limit(10)` alone writes `order by (select null) offset 0 rows fetch next @P1 rows only`, so the 10 rows are whichever the server finds first. Add an `order_by` when the rows matter, as on any database.
- **A set operation or a `select distinct` with no `order by` gets `order by 1`.** SQL Server refuses `order by (select null)` there with errors 104 and 145, so the compiler orders by the first column, which is an order you did not ask for either. The same rules hold inside a subquery.

An `offset` with no `limit` writes `offset .. rows` and no `fetch`. `limit(0)` is the server's error 10744, because `fetch next 0 rows` is not allowed.

Placeholders are `@P1`, `@P2`, and so on, which is what `tiberius` names its parameters.

## `returning` is `output` {#output}

SQL Server has no `returning`. It has `output`, which sits in the middle of the statement and names the table as `inserted` or `deleted`. The compiler writes `output` for the `returning` of an insert, an update, a delete, and a merge, so the code is the same as on Postgres:

```rust
let query = db
    .insert_into("wizard")
    .values([("first_name", "Harry".into()), ("last_name", "Potter".into())])
    .returning(["id", "first_name"])
    .compile()?;
println!("{}", query.sql);

let query = db.update_table("wizard").set("age", 18).and_where("id", "=", 1).returning(["age"]).compile()?;
println!("{}", query.sql);

let query = db.delete_from("wizard").and_where("id", "=", 1).returning_all().compile()?;
println!("{}", query.sql);
```

```text
insert into [wizard] ([first_name], [last_name]) output inserted.[id], inserted.[first_name] values (@P1, @P2)
update [wizard] set [age] = @P1 output inserted.[age] where [id] = @P2
delete from [wizard] output deleted.* where [id] = @P1
```

An insert and an update read the new row (`inserted.`), a delete reads the old one (`deleted.`), and `returning_all` is `inserted.*` or `deleted.*`. A table qualifier on a column is dropped, because `output` takes only those two prefixes. A merge writes `inserted.`, so a row the merge deleted reads as NULLs.

SQL Server rejects `output` on a table that has an enabled trigger, with error 334. A table with a trigger needs the statement without `returning`, and then a second query for the keys:

```rust
let error = db
    .insert_into("wizard")
    .values([("first_name", "Ron".into()), ("last_name", "Weasley".into())])
    .returning(["id"])
    .execute()
    .await
    .unwrap_err();
println!("{error}");
```

```text
database error: error 334 (state 1, class 16): The target table 'wizard' of the DML statement cannot have any enabled triggers if the statement contains an OUTPUT clause without INTO clause.
```

`insert_id` is always `None` on SQL Server, because the server reports no key per statement. Read a generated key with `returning`.

## Tables and column types {#schema}

The schema builders write T-SQL, and a portable type name maps to the SQL Server type:

| You write | The column is |
| --- | --- |
| `boolean` | `bit` |
| `uuid` | `uniqueidentifier` |
| `text` and `json` | `nvarchar(max)` |
| `timestamp` | `datetime2` |
| `timestamptz` | `datetimeoffset` |

Any other name goes through as written. The list of accepted types also has `nvarchar(n)`, `nvarchar(max)`, `varchar(max)`, `bit`, `uniqueidentifier`, `datetime2`, and `datetimeoffset`. A bare `nvarchar` is refused, because T-SQL gives it one character in a column.

```rust
let query = db
    .schema()
    .create_table("spell")
    .add_column_with("id", "integer", |col| col.primary_key())
    .add_column_with("name", "text", |col| col.not_null())
    .add_column_with("forbidden", "boolean", |col| col.not_null().default_to(false))
    .add_column("book_id", "uuid")
    .add_column("learned_at", "timestamp")
    .compile()?;
println!("{}", query.sql);
```

```text
create table [spell] ([id] integer primary key, [name] nvarchar(max) not null, [forbidden] bit default 0 not null, [book_id] uniqueidentifier, [learned_at] datetime2)
```

Three more SQL Server habits:

- **An identity column is raw.** The builders refuse `generated .. as identity`, which is the Postgres form. Write the type as `sql::raw("int identity")`, and read the key back with `returning`. An identity column takes no explicit key unless the statement is wrapped in `set identity_insert`.
- **`alter table` has no `column` keyword.** The compiler writes `add [colour] nvarchar(40)` and `alter column [name] nvarchar(200)`, which is what T-SQL takes. The forms T-SQL has no syntax for (`set not null`, `drop not null`, `set default`, `drop default`, `rename column`, and `rename to`) are not refused: the server answers with a syntax error. Renames are `sp_rename` calls, which you write as raw SQL.
- **`drop column` fails on a column with a default constraint.** SQL Server wants the constraint dropped first, and the builders do not name it.

## What SQL Server cannot run {#limits}

The compiler refuses a clause that T-SQL has no syntax for when the query compiles, with `Error::UnsupportedClause` naming "SQL Server", and does not wait for the server to reject it. These are refused:

- upserts: `on conflict`, `on constraint`, `insert ignore`, `on duplicate key update`, `replace into`, and the SQLite `insert or` forms. Use `merge_into`, which SQL Server runs, or an update and an insert in one transaction;
- row locks: `for update`, `for share`, `for key share`, and `skip locked`;
- `materialized` on a common table expression, `lateral` joins, `filter (where ..)` on an aggregate, `between symmetric`, `intersect all`, `except all`, and `distinct on`;
- `deferrable` on a constraint, `unsigned` on a column, `generated .. as identity`, and stored generated columns;
- JSON path and operator chains, and `explain` formats;
- `order by` and `limit` on an `update` or a `delete`, and an `update` or a `delete` over several tables;
- `modify column` and `add index` inside `alter table`;
- `if not exists` on `create table` and on `create index`. `drop index if exists` runs.

```rust
let error = db
    .insert_into("house")
    .values([("id", 2.into()), ("name", "Slytherin".into())])
    .on_conflict(|conflict| conflict.column("id").do_nothing())
    .compile()
    .unwrap_err();
println!("{error}");
```

```text
SQL Server cannot run `on conflict`
```

A `merge` ends with the `;` that T-SQL needs. SQL Server also reads a second statement in a raw query, where the other drivers refuse one, because T-SQL separates statements by keyword as well as by `;` and no scan of the text can find every case. Raw SQL takes trusted text only, as it does everywhere in Kiseri.

A few forms have no clause to refuse them, so they reach the server and fail there: `then do nothing` in a merge, a generated column without `stored`, and `explain` with no format.

[Limitations](/guide/limitations#mssql-driver) lists the rest.

## Transactions {#transactions}

A transaction takes an isolation level, and the driver always sends one on `begin`: read committed when you name none. SQL Server keeps the level on the session after the transaction ends, so the driver puts it back to read committed on a commit, a rollback, and a drop, and a reused connection never inherits a level. `Snapshot` needs the database to allow it (`alter database .. set allow_snapshot_isolation on`).

This snippet runs a transaction at the snapshot level and reads the level back from the server:

```rust
use kiseri::driver::IsolationLevel;
use kiseri::sql;

let level = db
    .transaction()
    .set_isolation_level(IsolationLevel::Snapshot)
    .execute(async |trx| {
        sql::raw("select cast(transaction_isolation_level as bigint) as level from sys.dm_exec_sessions where session_id = @@spid")
            .execute(trx)
            .await
    })
    .await?;
println!("{}", level[0].get::<i64>("level")?);
```

```text
5
```

The numbers are 1 read uncommitted, 2 read committed, 3 repeatable read, 4 serializable, and 5 snapshot.

SQL Server has no read only transaction, so an access mode is ignored. `XACT_ABORT` stays off, the server's default, so a failed statement leaves the transaction open and later statements can run, as in Kysely. A deadlock is different: the server picks a victim (error 1205) and ends its transaction on its own. The driver notes that, so a later `commit` is `Error::TransactionAborted`, and the connection is closed rather than returned to the pool.

Unlike MySQL, DDL is transactional on SQL Server: a `create table` inside a transaction rolls back with it.

### Savepoints {#savepoints}

Savepoints work, and T-SQL spells them differently. `savepoint` is `save transaction`, and `rollback_to_savepoint` is `rollback transaction`. T-SQL consumes the savepoint when you roll back to it, so the driver saves it again right after, and you can roll back to the same name twice. `release_savepoint` has no T-SQL statement, so it sends nothing and succeeds. A name longer than 32 characters fails on the server with error 103.

```rust
let trx = db.start_transaction().execute().await?;
trx.insert_into("house").values([("id", 3.into()), ("name", "Ravenclaw".into())]).execute_result().await?;
trx.savepoint("sorted").await?;
trx.insert_into("house").values([("id", 4.into()), ("name", "Hufflepuff".into())]).execute_result().await?;
trx.rollback_to_savepoint("sorted").await?;
trx.insert_into("house").values([("id", 5.into()), ("name", "Slytherin".into())]).execute_result().await?;
trx.rollback_to_savepoint("sorted").await?;
trx.release_savepoint("sorted").await?;
trx.commit().await?;

let houses = db.select_from("house").select(["name"]).order_by("id").execute().await?;
let names: Vec<String> = houses.iter().map(|house| house.get::<String>("name")).collect::<Result<_, _>>()?;
println!("{names:?}");
```

```text
["Gryffindor", "Ravenclaw"]
```

## Values {#values}

A parameter binds as a typed `sp_executesql` parameter, and a column decodes by the type the server reports. A statement with no parameter is sent without `@params`, because SQL Server refuses `create trigger` inside `sp_executesql` with parameters. These tables are what the snippet after them uses:

```sql
create table house (id int primary key, name nvarchar(100) not null constraint uq_house_name unique);
create table wizard (
  id int identity primary key,
  first_name nvarchar(100) not null,
  last_name nvarchar(100) not null,
  house_id int,
  age tinyint,
  constraint fk_wizard_house foreign key (house_id) references house (id)
);
create table letter (
  id int primary key,
  body nvarchar(max),
  owl uniqueidentifier,
  written_on date,
  delivered_at datetimeoffset(6),
  postage decimal(10, 2),
  sealed bit
);
```

| You bind | It is sent as |
| --- | --- |
| Integers | `bigint` |
| `f64` | `float(53)`. NaN and infinity are refused, because SQL Server has no such value |
| `bool` | `bit` |
| `String` | `nvarchar(4000)`, or `nvarchar(max)` past 4000 bytes |
| `Vec<u8>` | `varbinary(8000)`, or `varbinary(max)` past that |
| `serde_json::Value` (`json`) | JSON text in `nvarchar` |
| `uuid::Uuid` (`uuid`) | `uniqueidentifier` |
| `jiff` values (`jiff`) | `date`, `time(7)`, `datetime2(7)`, and `datetimeoffset(7)` at offset 0 |
| `Value::Null` | An `nvarchar(4000)` null |

| The column | It decodes to |
| --- | --- |
| `bit` | `Value::Bool` |
| `tinyint` to `bigint` | `Value::I64` |
| `real`, `float` | `Value::F64` |
| `decimal`, `numeric`, `money`, `smallmoney` | Their exact text, with the column's scale (four places for `money`), because `Value` has no decimal type. Read it with `get::<String>` |
| `char`, `varchar`, `nchar`, `nvarchar`, `text`, `xml` | `Value::Text` |
| `binary`, `varbinary`, `image` | `Value::Bytes` |
| `uniqueidentifier` | `Value::Uuid` with the `uuid` feature, and hyphenated text without it |
| `date`, `time`, `datetime2`, `datetime`, `smalldatetime` (`jiff`) | `Value::Date`, `Value::Time`, and `Value::DateTime` |
| `datetimeoffset` (`jiff`) | `Value::Timestamp` |

SQL Server stores JSON as text in `nvarchar`, so a JSON value comes back as `Value::Text`. Without the `jiff` feature, a date or time column is an `Error::Decode` that names the feature.

A `Value::Null` is an `nvarchar(4000)` null, and SQL Server converts that to every column type except `binary`, `varbinary`, and `image`, where it is error 257. To write a null into one of those, use `cast(null as varbinary(max))` in raw SQL.

This snippet runs with the `json`, `uuid`, and `jiff` features on. It creates the tables first, with `run_statement`, the helper from [A schema to run against](/guide/running-queries#a-schema-to-run-against):

```rust
use jiff::civil::date;
use kiseri::Kiseri;
use kiseri_mssql::{MssqlDialect, MssqlDriver};
use serde_json::json;
use uuid::Uuid;

let driver = MssqlDriver::connect("mssql://harry:Expecto-Patronum1@db.example.com:1433/hogwarts")?;
run_statement(&driver, "create table house (id int primary key, name nvarchar(100) not null constraint uq_house_name unique)").await?;
run_statement(
    &driver,
    "create table wizard (id int identity primary key, first_name nvarchar(100) not null, last_name nvarchar(100) not null, house_id int, age tinyint, constraint fk_wizard_house foreign key (house_id) references house (id))",
)
.await?;
run_statement(
    &driver,
    "create table letter (id int primary key, body nvarchar(max), owl uniqueidentifier, written_on date, delivered_at datetimeoffset(6), postage decimal(10, 2), sealed bit)",
)
.await?;
let db = Kiseri::new(MssqlDialect::new(driver));

db.insert_into("house").values([("id", 1.into()), ("name", "Gryffindor".into())]).execute_result().await?;
let harry = db
    .insert_into("wizard")
    .values([("first_name", "Harry".into()), ("last_name", "Potter".into()), ("house_id", 1.into()), ("age", 17.into())])
    .returning(["id", "first_name"])
    .execute()
    .await?;
println!("{} {}", harry[0].get::<i64>("id")?, harry[0].get::<String>("first_name")?);

let owl = Uuid::parse_str("6f1b9c3e-2a4d-4c8e-9b1a-5d7e8f0a1b2c").unwrap();
let delivered_at: jiff::Timestamp = "1991-07-31T07:30:05Z".parse().unwrap();
db.insert_into("letter")
    .values([
        ("id", 1.into()),
        ("body", json!({"to": "Harry Potter", "from": "Hogwarts"}).into()),
        ("owl", owl.into()),
        ("written_on", date(1991, 7, 30).into()),
        ("delivered_at", delivered_at.into()),
        ("postage", "1.50".into()),
        ("sealed", true.into()),
    ])
    .execute_result()
    .await?;
let letter = db
    .select_from("letter")
    .select_all()
    .and_where("owl", "=", owl)
    .execute_take_first_or_throw()
    .await?;
println!("{:?}", letter.values());
```

```text
1 Harry
[I64(1), Text("{\"from\":\"Hogwarts\",\"to\":\"Harry Potter\"}"), Uuid(6f1b9c3e-2a4d-4c8e-9b1a-5d7e8f0a1b2c), Date(1991-07-30), Timestamp(1991-07-31T07:30:05Z), Text("1.50"), Bool(true)]
```

The JSON keys come back in the order `serde_json` wrote them, which is alphabetical. The `postage` column is `decimal(10, 2)`, so it reads as the text `1.50`.

## Errors {#errors}

A server error is an `Error::Database`, and `DatabaseError::code()` is the error number as text, such as `"2627"`, the number SQL Server's own tools show. `MssqlError` has the state and the class (the severity) too, through `as_any()`: `state()` and `class()`.

| `kind()` | Error numbers |
| --- | --- |
| `UniqueViolation` | 2627, 2601 |
| `NotNullViolation` | 515 |
| `ForeignKeyViolation` | 547 on a `FOREIGN KEY` or `REFERENCE` constraint |
| `CheckViolation` | 547 on a `CHECK` constraint |
| `Other` | Every other number |

Error 547 covers both constraint kinds, so the kind comes from the word in the message. `constraint()` and `table()` are read from the message too. A statement the server killed (error 596) is `Error::Cancelled`, and a failure of the connection is `Error::Driver`.

The message of a duplicate key names the colliding value, which may be personal data, so `MssqlError` cuts that sentence and what follows it. A message in a language the driver does not know is replaced by a fixed text for the same reason. Other messages can still quote a value the server failed to convert, so treat an error text as sensitive.

```rust
let duplicate = db
    .insert_into("house")
    .values([("id", 9.into()), ("name", "Gryffindor".into())])
    .execute_result()
    .await
    .unwrap_err();
println!("{duplicate}");
if let kiseri::Error::Database(database) = &duplicate {
    println!("{:?} {:?} {:?} {:?}", database.kind(), database.code(), database.constraint(), database.table());
}

let orphan = db
    .insert_into("wizard")
    .values([("first_name", "Draco".into()), ("last_name", "Malfoy".into()), ("house_id", 99.into())])
    .execute_result()
    .await
    .unwrap_err();
println!("{orphan}");
```

```text
database error: error 2627 (state 1, class 14): Violation of UNIQUE KEY constraint 'uq_house_name'. Cannot insert duplicate key in object 'dbo.house'.
UniqueViolation Some("2627") Some("uq_house_name") Some("house")
database error: error 547 (state 0, class 16): The INSERT statement conflicted with the FOREIGN KEY constraint "fk_wizard_house". The conflict occurred in database "kiseri_test", table "dbo.house", column 'id'.
```

## Cancellation {#cancellation}

`tiberius` is not cancel-safe, and it cannot cancel a statement once its future is dropped. So each statement runs on a task of the tokio runtime that owns the connection, and a dropped future or stream leaves the task while a cleanup follows the cancel strategy:

- `CancelQuery`, the default, and `KillSession` both send `KILL <session id>` from a second connection and close the cancelled connection. SQL Server has no `KILL QUERY`, and it cannot stop one statement and keep the session. The server rolls back the session's open transaction.
- `IgnoreQuery` waits for the statement to end, rolls back an open transaction, and returns the connection to the pool.

`KILL` needs the `ALTER ANY CONNECTION` permission, which a `sysadmin` or `processadmin` member has. Without it the `KILL` fails, the driver closes the connection anyway, and the server stops the statement when it next writes to the closed socket.

This query waits for thirty seconds on the server. The timeout drops its future after 300 milliseconds, and the server ends the wait:

```rust
use std::time::Duration;

use kiseri::sql;

let outcome = tokio::time::timeout(Duration::from_millis(300), sql::raw("waitfor delay '00:00:30'").execute(&db)).await;
println!("timed out: {}", outcome.is_err());

let houses = db.select_from("house").select(["name"]).execute().await?;
println!("the next query ran: {} houses", houses.len());
```

```text
timed out: true
the next query ran: 2 houses
```

See [Cancellation](/guide/operations/cancellation#sql-server).

A row stream reads the result as the server sends it, so a consumer that stalls holds the connection, and its locks, for as long.

## Migrations {#migrations}

DDL is transactional on SQL Server, so a migration that fails halfway leaves nothing behind, as on Postgres and DuckDB. The migrator takes its lock with `sp_getapplock` on the session, polls it every 100 milliseconds, and frees it with `sp_releaseapplock`. A run whose connection closes frees the lock with it. The lock's name is `kiseri_migration_<database name>`, so two migration tables in one database share one lock.

T-SQL has no `create table if not exists`, so the migrator looks for its table first and creates it without the clause. The table's `executed_at` column is `datetime2`.

A raw statement that sets a session option, creates a temporary table, or takes an application lock leaves it on the pooled connection, because `tiberius` cannot reset a connection. Keep such statements inside one migration.

## The `kiseri` command {#cli}

`kiseri-cli` reaches SQL Server behind its `mssql` feature, which is on by default, so the release archives, the Homebrew formula, and the Docker image carry it. A `mssql://` URL picks it:

```sh
kiseri --database-url 'mssql://harry:Expecto-Patronum1@localhost:1433/hogwarts?trust_server_certificate=true' migration:run
```

- The CLI takes the URL form only. An ADO string has no `://`, so it prints as `<hidden>` and is not a CLI form.
- TLS is the URL's `encrypt` and `trust_server_certificate`. The CLI has no certificate file option for SQL Server.
- `database:create` runs `create database` on the server's `master` database, so a login whose default database is the one you are creating still connects. `database:drop` refuses `master`, `model`, `msdb`, and `tempdb`, ends the other sessions with `alter database .. set single_user with rollback immediate`, and drops the database. A drop that fails after that leaves the database in single-user mode, and the next `database:drop` clears it.
- `migration:fresh` drops each table's foreign keys first, because SQL Server has no `cascade`, then the views and the tables one by one.
- `migration:reset`, `migration:fresh`, `database:drop`, and `database:reset` ask for the database name before they run against a host that is not `localhost` or a loopback address, as for MySQL.
- `schema:generate` writes every SQL Server column as `kiseri::Value`.

See [Configuration](/guide/cli/configuration#the-database-url).

## Known limits {#known-limits}

- **SQL Server 2022 and 2025 only.** On 2019, `is distinct from`, `greatest`, `least`, and `json_object` fail.
- **SQL logins only.** No Windows, Kerberos, NTLM, or Entra authentication.
- **TLS builds C code.** The driver's `aws-lc-rs` needs a C compiler.
- **A table with a trigger rejects `returning`** (error 334).
- **No upsert.** `on conflict` and its relatives are refused. Use `merge_into`.
- **A `limit` with no `order by` is unordered.** The compiler adds `order by (select null)`, and `limit(0)` is the server's error 10744.
- **Some `alter table` forms reach the server and fail there:** `set` and `drop` of `not null` and `default`, and the renames.
- **No `top`, no `fetch`, no table hints, and no `output .. into`** in Kiseri's API.
- **`KILL` needs `ALTER ANY CONNECTION`.** A login without it still has its connection closed, and the statement runs until the server notices.
- **A pooled connection keeps what raw SQL sets on it.** `tiberius` cannot reset a connection.
- **Windows is not tested.**
