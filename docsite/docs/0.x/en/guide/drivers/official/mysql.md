---
title: MySQL driver
description: Connect to MySQL, set the pool, turn on TLS, and see how the session, values, errors, and transactions behave, and what MySQL cannot run.
---

# MySQL driver

`kiseri-mysql` runs Kiseri on MySQL. It has the MySQL dialect and a driver on `mysql_async`, with a pool of connections of its own. The driver runs on tokio.

The same crate and driver run MariaDB, with a dialect of its own: see [MariaDB](/guide/drivers/official/mariadb). `kiseri_mysql::connect(url).await` reads the server's flavor and returns the dialect that matches, so code that must run on either needs no branch. This page uses `MysqlDialect`, which is the pick for a MySQL server.

## Install

```toml
[dependencies]
kiseri = "0.9"
kiseri-mysql = "0.9"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

`mysql_async` panics on any executor but tokio, so every call must run under a tokio runtime, and the driver must be built inside it. The crate has these features:

- `driver` is on by default. It builds `MysqlDriver` and the libraries it wraps. With `default-features = false` the crate is the dialect alone: `MysqlDialect::compile_only()` compiles MySQL SQL and no database client is built.
- `tls` adds encrypted connections: see [TLS](#tls).
- `json`, `uuid`, and `jiff` turn on the feature of `kiseri` that has the same name and make the driver bind and decode those values: see [Values](#values).

## Supported versions {#supported-versions}

Kiseri supports MySQL 8.4 and newer, and CI runs its MySQL suite on 8.4 and 9.7. MySQL 8.0 reached end of life on 30 April 2026 and is not supported. MariaDB has its own [versions](/guide/drivers/official/mariadb#supported-versions). The versions are in the [table of supported versions](/guide/limitations#supported-database-versions).

## Connect {#connect}

`MysqlDriver::connect(url)` builds a pool from a `mysql://` URL. Call it inside a tokio runtime:

```rust
use kiseri::Kiseri;
use kiseri_mysql::{MysqlDialect, MysqlDriver};

let driver = MysqlDriver::connect("mysql://hermione:crookshanks@db.example.com:3306/hogwarts")?;
let db = Kiseri::new(MysqlDialect::new(driver));
```

Two things to know about `connect`:

- **It is lazy.** The pool opens connections on first use, so a wrong host or password fails the first query, not this call. An unreachable host is an `Error::Driver`.
- **It has no encryption.** Without the `tls` feature and `require_ssl=true` in the URL, every query and result crosses the network in the clear. Use it on a local or otherwise trusted network, or turn on [TLS](#tls).

An error and the builder's `Debug` output never contain the URL, so the password stays out of logs.

## The pool and the statement cache {#pool}

`MysqlDriver::builder(url)` returns a `MysqlDriverBuilder`. `connect(url)` is the same as `builder(url).build()`.

| Method | Sets | Default |
| --- | --- | --- |
| `max_size(n)` | The most connections the pool holds open. At least one | Two per logical CPU |
| `wait_timeout(duration)` | How long a query waits for a free connection before it fails with `Error::ConnectionBusy` | 5 seconds |
| `statement_cache_size(n)` | How many prepared statements each connection keeps, by SQL text. `0` turns the cache off | 100 |

`build()` returns `Error::Driver` when the URL does not parse, no tokio runtime is running, or `max_size` is zero. A URL parameter whose value is rejected names the parameter and leaves the value out. A `mariadb://` URL is read as `mysql://`. A wait always has a limit: there is no way to wait for ever.

```rust
use std::time::Duration;

use kiseri::Kiseri;
use kiseri_mysql::{MysqlDialect, MysqlDriver};

let driver = MysqlDriver::builder("mysql://hermione:crookshanks@db.example.com:3306/hogwarts")
    .max_size(16)
    .wait_timeout(Duration::from_secs(2))
    .statement_cache_size(50)
    .build()?;
let db = Kiseri::new(MysqlDialect::new(driver));
```

Two settings are fixed: a connection takes at most 5 seconds to open, and a connection that sat idle for 30 seconds is tested before the pool hands it out, so a link that died quietly costs one test and not a hung query. When the cache is full, the statement used least recently is closed on the server.

## TLS {#tls}

Turn on the `tls` feature of `kiseri-mysql` and ask for TLS in the URL. It supports TLS 1.2 and 1.3, through `rustls` on `ring` with the certificates of `webpki-roots`, so no OpenSSL is needed:

```toml
kiseri-mysql = { version = "0.9", features = ["tls"] }
```

The URL decides how strict the check is:

| URL parameter | What happens |
| --- | --- |
| `require_ssl=true` | The connection is encrypted. The certificate chain is checked against the bundled `webpki-roots` certificates, not the system's store, and the host name must match the certificate |
| `require_ssl=true&verify_ca=false` | The connection is encrypted, but any certificate is accepted. Nothing proves who answered, so a machine in the middle can read and change the traffic |

A server with a certificate of its own, such as the one MySQL makes for itself when you install it, or one signed by a private authority, fails the first form with `invalid peer certificate: UnknownIssuer`, because neither is in the bundled list. `mysql_async` reads a private root certificate from its own options and not from the URL, so give the builder the PEM text of the authority's root certificate. Its certificates are trusted next to the bundled ones, and the URL must still ask for TLS:

```rust
use kiseri::Kiseri;
use kiseri_mysql::{MysqlDialect, MysqlDriver};

let pem = std::fs::read("certs/hogwarts-root.pem")?;
let driver = MysqlDriver::builder("mysql://hermione:crookshanks@db.hogwarts.test:3306/hogwarts?require_ssl=true")
    .root_certificate(pem)
    .build()?;
let db = Kiseri::new(MysqlDialect::new(driver));
```

`kiseri_mysql::connect_with(builder)` does the same and picks the MySQL or MariaDB dialect from the server, as `connect(url)` does. The host name must still match the certificate. `verify_identity=false` does not skip that check: `mysql_async` 0.37.1 misses the name error `rustls` 0.23 returns, so a name that does not match fails anyway. Without a root certificate you can name, accept the `verify_ca=false` trade-off on a network you control:

```rust
use kiseri::Kiseri;
use kiseri_mysql::{MysqlDialect, MysqlDriver};

let driver = MysqlDriver::connect("mysql://hermione:crookshanks@db.example.com:3306/hogwarts?require_ssl=true&verify_ca=false")?;
let db = Kiseri::new(MysqlDialect::new(driver));
```

`mysql_async` builds its TLS settings from the process-wide default `rustls` crypto provider. When a URL asks for TLS and the program has not installed a provider, the driver installs `ring`, so a program that also links `kiseri-mssql` (which brings `aws-lc-rs`) does not panic on the first TLS connection. To use another provider, call `rustls::crypto::CryptoProvider::install_default` before you build the driver.

A build without the `tls` feature refuses a URL that asks for TLS, with a message that says the build has no TLS support. The `kiseri` command is built with it, so it reaches a remote MySQL server over TLS: see [Configuration](/guide/cli/configuration#the-database-url).

## What every connection sets up {#session}

Each connection runs one setup statement when it opens, and again after the pool resets it, so every query sees the same session:

- The character set is `utf8mb4`.
- `time_zone` is `+00:00`, so a `timestamp` column is an instant.
- `NO_BACKSLASH_ESCAPES` is taken out of `sql_mode`, and the server's other modes stay. The compiler writes a text value that has to be part of the SQL (a column default) with `\` and `'` doubled, and under that mode `\` is an ordinary character.
- An `update` reports the rows it matched, not only the rows it changed, as SQLite and Postgres do. A `client_found_rows=false` in the URL is overridden.
- A connection goes to the host the URL names, never to a Unix socket that the server announces after the handshake.

## Values {#values}

A parameter binds as the type below, and a column decodes by the type the server reports. These tables are what the snippet after them uses:

```sql
create table house (id int primary key, name varchar(100) not null unique);
create table wizard (
  id int unsigned auto_increment primary key,
  first_name varchar(100) not null,
  last_name varchar(100) not null,
  house_id int,
  age tinyint unsigned,
  foreign key (house_id) references house (id)
);
create table spell (id bigint auto_increment primary key, name varchar(100) not null, mana decimal(10, 2));
create table letter (id int primary key, body json, owl char(36), written_on date, delivered_at timestamp(6) null);
```

| You bind | It is sent as |
| --- | --- |
| Integers and `f64` | The matching number |
| `bool` | `0` or `1` |
| `String` | Text in `utf8mb4` |
| `Vec<u8>` | Bytes |
| `serde_json::Value` (`json`) | JSON text |
| `uuid::Uuid` (`uuid`) | Its hyphenated text. For a `binary(16)` column, write `uuid_to_bin(?)` |
| `jiff` values (`jiff`) | A date, a time, or a date and time, with microseconds: finer digits are dropped. A `Timestamp` is written as UTC |

| The column | It decodes to |
| --- | --- |
| `tinyint` to `bigint`, signed or unsigned | `Value::I64`. An unsigned value above `i64::MAX` is an `Error::Decode` that names the column |
| `float`, `double` | `Value::F64` |
| `decimal` | Its exact decimal text, because `Value` has no decimal type. Read it with `get::<String>` |
| `char`, `varchar`, `text`, `enum`, `set` | `Value::Text` |
| `binary`, `varbinary`, `blob`, `bit` | `Value::Bytes` |
| `json` (`json`) | `Value::Json` |
| `date`, `time`, `datetime`, `timestamp` (`jiff`) | `Value::Date`, `Value::Time`, `Value::DateTime`, and `Value::Timestamp`. A zero date, and a `time` outside 00:00:00 to 23:59:59, are an `Error::Decode` |

Without the `jiff` feature, a date or time column is an `Error::Decode` that tells you to cast it to `char` in the query.

`insert_id` is the auto-increment value of the first row an insert wrote, also for a multi-row insert, because that is what the server reports. SQLite reports the id of the last row. It is `None` for a statement that returns columns.

This snippet runs with the `json`, `uuid`, and `jiff` features on. It creates the tables first, with `run_statement`, the helper from [A schema to run against](/guide/running-queries#a-schema-to-run-against):

```rust
use jiff::civil::date;
use kiseri::Kiseri;
use kiseri_mysql::{MysqlDialect, MysqlDriver};
use serde_json::json;
use uuid::Uuid;

let driver = MysqlDriver::connect("mysql://hermione:crookshanks@db.example.com:3306/hogwarts")?;
run_statement(&driver, "create table house (id int primary key, name varchar(100) not null unique)").await?;
run_statement(
    &driver,
    "create table wizard (id int unsigned auto_increment primary key, first_name varchar(100) not null, last_name varchar(100) not null, house_id int, age tinyint unsigned, foreign key (house_id) references house (id))",
)
.await?;
run_statement(
    &driver,
    "create table spell (id bigint auto_increment primary key, name varchar(100) not null, mana decimal(10, 2))",
)
.await?;
run_statement(
    &driver,
    "create table letter (id int primary key, body json, owl char(36), written_on date, delivered_at timestamp(6) null)",
)
.await?;
let db = Kiseri::new(MysqlDialect::new(driver));

db.insert_into("house").values([("id", 1.into()), ("name", "Gryffindor".into())]).execute_result().await?;
let harry = db
    .insert_into("wizard")
    .values([("first_name", "Harry".into()), ("last_name", "Potter".into()), ("house_id", 1.into()), ("age", 17.into())])
    .execute_result()
    .await?;
println!("{harry:?}");

db.insert_into("spell").values([("name", "Expecto Patronum".into()), ("mana", "12.5".into())]).execute_result().await?;
let spells = db.select_from("spell").select(["name", "mana"]).order_by("id").execute().await?;
for spell in &spells {
    println!("{}: {}", spell.get::<String>("name")?, spell.get::<String>("mana")?);
}

let owl = Uuid::parse_str("6f1b9c3e-2a4d-4c8e-9b1a-5d7e8f0a1b2c").unwrap();
let delivered_at: jiff::Timestamp = "1991-07-31T07:30:05Z".parse().unwrap();
db.insert_into("letter")
    .values([
        ("id", 1.into()),
        ("body", json!({"to": "Harry Potter", "from": "Hogwarts"}).into()),
        ("owl", owl.into()),
        ("written_on", date(1991, 7, 30).into()),
        ("delivered_at", delivered_at.into()),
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
InsertResult { insert_id: Some(1), num_inserted_or_updated_rows: Some(1) }
Expecto Patronum: 12.50
[I64(1), Json(Object {"from": String("Hogwarts"), "to": String("Harry Potter")}), Text("6f1b9c3e-2a4d-4c8e-9b1a-5d7e8f0a1b2c"), Date(1991-07-30), Timestamp(1991-07-31T07:30:05Z)]
```

The `owl` column is `char(36)`, so it comes back as text. The server also keeps the JSON keys in its own order, which is why `from` comes before `to`.

## Errors {#errors}

A server error is an `Error::Database`, and `DatabaseError::code()` is the error number as text, such as `"1062"`, the number that MySQL's own tools show. The SQLSTATE is shared between many errors, so `kiseri_mysql::MysqlError::sql_state()` has it separately, through `as_any()`.

| `kind()` | Error numbers |
| --- | --- |
| `UniqueViolation` | 1062, 1586 |
| `NotNullViolation` | 1048 |
| `ForeignKeyViolation` | 1451, 1452 |
| `CheckViolation` | 3819 |
| `Other` | Every other number |

The server gives no field for the constraint and the table, so `constraint()` and `table()` are read from the message. The message of a duplicate entry names the colliding value, which may be personal data, so `MysqlError` leaves the value out of what it prints and returns. A statement that is interrupted (error 1317, from `KILL QUERY`, and 3024, from `max_execution_time`) is `Error::Cancelled`. A URL parameter whose value is rejected names the parameter and leaves the value out.

```rust
let error = db.update_table("wizard").set("age", 4000).execute_result().await.unwrap_err();
println!("{error}");

let duplicate = db
    .insert_into("house")
    .values([("id", 2.into()), ("name", "Gryffindor".into())])
    .execute_result()
    .await
    .unwrap_err();
println!("{duplicate}");
if let kiseri::Error::Database(database) = &duplicate {
    println!("{:?} {:?} {:?} {:?}", database.kind(), database.code(), database.constraint(), database.table());
}
```

```text
database error: error 1264 (22003): Out of range value for column 'age' at row 1
database error: error 1062 (23000): Duplicate entry for key 'house.name'
UniqueViolation Some("1062") Some("name") Some("house")
```

## Transactions {#transactions}

A transaction takes an isolation level and an access mode, and the driver applies both: it sends `set transaction isolation level .., read only` and then `begin`. The `Snapshot` level does not exist on MySQL, so the driver refuses it before it sends anything. Savepoints work, and a transaction that is dropped before it ends is rolled back.

This snippet starts a read-only transaction on the `house` table above:

```rust
use kiseri::{AccessMode, IsolationLevel};

let trx = db
    .start_transaction()
    .set_isolation_level(IsolationLevel::Serializable)
    .set_access_mode(AccessMode::ReadOnly)
    .execute()
    .await?;
let houses = trx.select_from("house").select_all().execute().await?;
println!("{} houses", houses.len());
let error = trx
    .insert_into("house")
    .values([("id", 2.into()), ("name", "Ravenclaw".into())])
    .execute_result()
    .await
    .unwrap_err();
println!("{error}");
trx.rollback().await?;
```

```text
1 houses
database error: error 1792 (25006): Cannot execute statement in a READ ONLY transaction.
```

Three things differ from Postgres and SQLite:

- **A DDL statement commits at once.** `create table`, `alter table`, and the other schema statements end the transaction they run in, and MySQL cannot roll them back. A schema builder used inside a transaction does not join it. See [Migrations on MySQL](/guide/migrations#databases-that-cannot-roll-back-ddl).
- **A deadlock rolls the transaction back.** The server picks a victim (error 1213) and rolls its transaction back on its own. The driver notes that, so a later `commit` is `Error::TransactionAborted`.
- **The text protocol carries transaction control.** MySQL refuses to prepare `begin`, `savepoint`, and the like, so the driver sends them as text. Caller SQL on that path must be exactly one of those statements: a second statement is refused before anything is sent. A query you build otherwise goes over the binary protocol as a prepared statement, with its values bound, and the server rejects a second statement in it.

## Cancellation {#cancellation}

`mysql_async` is not cancel-safe: a query future that is dropped leaves the connection one answer behind. So each statement runs on a task of the tokio runtime that owns the connection, and a dropped future or stream leaves the task running while a cleanup task follows the cancel strategy:

- `CancelQuery`, the default, sends `KILL QUERY` from a second connection and waits for the statement to end. The connection is then reset and goes back to the pool.
- `KillSession` sends `KILL` and closes the connection.
- `IgnoreQuery` waits for the statement to finish, then resets the connection.

A reset ends a transaction, and frees `get_lock` locks and temporary tables. If the `KILL` cannot be sent, or the cleanup takes more than 30 seconds, the connection is closed instead. See [Cancellation](/guide/operations/cancellation#mysql).

A row stream reads the result as the server sends it, so a consumer that stalls longer than the server's `net_write_timeout` (60 seconds by default) between two chunks loses the connection.

## Migrations {#migrations}

MySQL has no DDL inside a transaction, so a migration is not atomic here: a statement that fails halfway leaves the statements before it applied, and no row in the migration table. The migrator takes its lock with `get_lock`, which belongs to the session. [Migrations on MySQL](/guide/migrations#databases-that-cannot-roll-back-ddl) shows how to recover.

## What MySQL cannot run {#limits}

The compiler refuses a clause that MySQL cannot run when the query compiles, with `Error::UnsupportedClause`, and does not wait for the server to reject it. These are refused: `returning` on insert, update, and delete, `on conflict`, `full join`, `filter (where ..)` on an aggregate, a `materialized` common table expression, `update .. from`, `deferrable` and `initially deferred` on a constraint, `if not exists` on `create index`, `if exists` on `drop index`, a partial index (`where` on `create index`), a `with` before `insert`, the row locks `for no key update` and `for key share`, and an `offset` with no `limit`. Use the MySQL forms: [`ignore` and `on_duplicate_key_update`](/guide/query-builder/writes#mysql-writes) instead of `on conflict`, and `insert_id` instead of `returning`.

Two cases are left to the server:

- **A `cast` to a type MySQL's `cast` does not take.** MySQL takes `signed`, `unsigned`, `decimal`, `char`, `date`, `datetime`, `time`, `json`, `binary`, `double`, `float`, `real`, and `year`. `integer`, `bigint`, `varchar(n)`, `numeric`, `boolean`, and `timestamp` are errors from the server. Kiseri does not rewrite them: it passes the name through, as Kysely does, except that `text` is written as `char`.
- **`nulls not distinct` on an index.** The compiler writes it, and MySQL rejects the index.

[Limitations](/guide/limitations#mysql-driver) lists the rest.

## MySQL-only builder methods {#builders}

The builders have methods that only MySQL runs, and SQLite and Postgres refuse them with `UnsupportedClause`: `ignore` and `on_duplicate_key_update` on an insert, `order_by` and `limit` on an update and a delete ([Insert, update, delete, and merge](/guide/query-builder/writes#mysql-writes)), `modify_column` and `add_index` on `alter_table`, and `unsigned` on a column ([Tables](/guide/schema/tables#mysql-columns) and [Indexes](/guide/schema/indexes#mysql-indexes)).
