---
title: Errors
description: The Kiseri Error type, how to tell a constraint failure from other database errors, and where each error comes from.
---

# Errors

Every fallible call returns `kiseri::Result<T>`, which is `Result<T, kiseri::Error>`. `Error` is an enum with a `#[non_exhaustive]` marker, so a `match` on it needs a catch-all arm. It is `Clone`, because a builder returns its stored input error from each `compile()`, but it is not `PartialEq`: match on a variant instead.

## Where an error comes from

The builder methods never fail. A mistake in the input is kept and returned by `compile()`, and by every execute method, since they compile first. The first mistake wins.

| Variant | Meaning |
| --- | --- |
| `InvalidOperator { operator }` | A comparison used an operator outside the known list |
| `InvalidReference { reference }` | A table or column reference could not be parsed |
| `InvalidAlias { alias }` | An `as` alias could not be parsed |
| `InvalidOrderDirection { direction }` | An order direction that is neither `asc` nor `desc` |
| `EmptySelection { table }` | A `select` selects nothing |
| `EmptyInsert { table }` | An `insert` has neither rows nor `default values` |
| `EmptyUpdate { table }` | An `update` assigns no column |
| `InvalidImmediateValue { value }` | A value cannot be written into SQL text: bytes, a float that is not finite, or text given to a helper that takes numbers, booleans, and `null` only |
| `InvalidJoin { message }` | A join callback that adds no condition, or a join in an `update` with no `from` or in a `delete` with no `using` |
| `InvalidFunctionName { name }` | A function name that is not `name` or `schema.name` made of letters, digits, and underscores |
| `InvalidJsonArrayLocation { value }` | A JSON array location that is not an integer or `#-` plus digits |
| `InvalidCase { message }` | A hand-built `case` node with no `when`, or a `when` with no `then` (the builders cannot make one) |
| `InvalidOnConflict { message }` | An `on_conflict` with two kinds of target, no action, both `do_nothing` and an update, or `do_update_set` with no assignment |
| `InvalidMerge { message }` | A `merge_into` with no `when` branch, `then_update_set` with no assignment, or `then_insert_values` with no value |
| `UnsupportedClause { clause, dialect }` | The database cannot run a clause the query uses, such as a lateral join on SQLite |
| `InvalidDataType { data_type }` | A schema builder was given a data type that is not in the fixed list and is not an expression |
| `InvalidColumnDefinition { message }` | A column option that needs another, such as `on_delete` without `references` |

A query that compiles can still fail to run or to decode:

| Variant | Meaning |
| --- | --- |
| `Migration(Arc<MigrationError>)` | A migration could not be read or validated, or failed to run. See [Migrations](/guide/migrations) |
| `Database(Arc<dyn DatabaseError>)` | The database rejected the query: a constraint failed, the SQL was invalid, a table does not exist. See [below](#databaseerror) |
| `NoResult` | A query that must return a row returned none (`execute_take_first_or_throw` and its `_as` form) |
| `NoDriver` | The dialect has no driver, as with `compile_only()` |
| `ConnectionBusy` | The driver's connection, or its pool, stayed busy past the driver's timeout |
| `TransactionAborted` | The transaction was rolled back, or the database ended it after an earlier error, so it takes no more queries. `commit` returns it when the database rolled back instead of committing |
| `TransactionCommitted` | The transaction was already committed |
| `Cancelled` | The database cancelled the query before it finished, whether this client asked (a dropped future that cancels) or another session did |
| `ColumnNotFound { column }` | A row has no column with this name or position |
| `Decode { column, message }` | A column value does not convert to the type you asked for. The message names the types, not the value |
| `Driver(Arc<dyn Error + Send + Sync>)` | A failure that is not the database rejecting a query: I/O, a closed connection, a pool error, a value that cannot be bound. Walk `source()` for the reason |

The snippets use `run_statement`, the helper from [A schema to run against](/guide/running-queries#a-schema-to-run-against).

```rust
use kiseri_postgres::PostgresDialect;
use kiseri_sqlite::SqliteDialect;
use kiseri::{Error, Kiseri};
use kiseri_sqlite::SqliteDriver;

let driver = SqliteDriver::in_memory()?;
run_statement(&driver, "create table house (id integer primary key, name text not null unique)").await?;
let db = Kiseri::new(SqliteDialect::new(driver.clone()));

println!("{}", db.select_from("house").select_all().and_where("id", "~~", 1).compile().unwrap_err());
println!("{}", db.select_from("house").select_all().and_where("id", "~~", 1).execute().await.unwrap_err());

let no_driver = Kiseri::new(PostgresDialect::compile_only());
println!("{}", no_driver.select_from("house").select_all().execute().await.unwrap_err());
println!("{}", db.select_from("house").select_all().execute_take_first_or_throw().await.unwrap_err());
println!("{}", Error::TransactionAborted);
```

```text
invalid operator `~~`
invalid operator `~~`
the dialect has no driver; it can compile queries but not run them
the query returned no row
the transaction was aborted
```

## DatabaseError

`Error::Database` holds a `dyn DatabaseError`, the part of a database error that is the same for every database:

| Method | Returns |
| --- | --- |
| `message()` | The message the database gave |
| `code()` | The database's code: a SQLSTATE on Postgres, the error number on MySQL, the extended result code on SQLite, the error number on SQL Server and ClickHouse, and nothing on DuckDB |
| `constraint()` | The name of the constraint that failed, when the database reports it |
| `table()` | The table the error concerns, when the database reports it |
| `kind()` | A `DatabaseErrorKind` to match on |
| `as_any()` | The error as `Any`, to downcast to the driver's own type |

`DatabaseErrorKind` is `UniqueViolation` (a unique or primary key constraint), `ForeignKeyViolation`, `NotNullViolation`, `CheckViolation`, or `Other` for everything else. It is `#[non_exhaustive]` too.

```rust
use kiseri::DatabaseErrorKind;

run_statement(
    &driver,
    "create table wizard (id integer primary key, first_name text not null, house_id integer references house (id), year integer check (year > 0))",
)
.await?;

db.insert_into("house").values([("name", "Gryffindor".into())]).execute_result().await?;

let result = db.insert_into("house").values([("name", "Gryffindor".into())]).execute_result().await;
match result {
    Ok(_) => println!("inserted"),
    Err(Error::Database(error)) if error.kind() == DatabaseErrorKind::UniqueViolation => {
        println!("already there: {}", error.message());
        println!("{:?} {:?} {:?}", error.code(), error.constraint(), error.table());
    }
    Err(other) => return Err(other),
}

let kind = |result: kiseri::Result<_>| match result {
    Err(Error::Database(error)) => Some(error.kind()),
    _ => None,
};
println!(
    "{:?}",
    kind(db.insert_into("wizard").values([("first_name", "Draco".into()), ("house_id", 9.into())]).execute_result().await)
);
println!("{:?}", kind(db.insert_into("wizard").values([("house_id", 1.into())]).execute_result().await));
println!(
    "{:?}",
    kind(db.insert_into("wizard").values([("first_name", "Luna".into()), ("year", 0.into())]).execute_result().await)
);
let error = db.select_from("owl").select_all().execute().await.unwrap_err();
println!("{error}");
```

```text
already there: UNIQUE constraint failed: house.name
Some("2067") None Some("house")
Some(ForeignKeyViolation)
Some(NotNullViolation)
Some(CheckViolation)
database error: no such table: owl (code 1)
```

What each driver fills in differs:

- **SQLite** reads the table of a unique or `not null` failure, and the constraint name of a `check` failure, from the message, because SQLite reports no more than that. A unique failure has no constraint name. The code is the extended result code, as text (`2067` above). SQLite's own error type is not public, so there is nothing to downcast to.
- **DuckDB** reports no code, constraint, or table of its own: the driver reads the kind from the text of the message, and the table of a `not null` or `check` failure. The key a duplicate key or foreign key message quotes is replaced with `(key hidden)`. See [DuckDB errors](/guide/drivers/official/duckdb#errors).
- **MySQL** reports the error number as the code (`"1062"` for a duplicate entry, the number MySQL's tools show), because the SQLSTATE is shared between many errors. `as_any()` downcasts to `kiseri_mysql::MysqlError`, whose `sql_state()` gives it. The server sends no field for the constraint and the table, so they are read from the message. The message of a duplicate entry names the colliding value, so `MysqlError` leaves the value out of what it prints and returns. MariaDB reports the same way, except that a failed check is error 4025 and a duplicate key names no table. See [MySQL driver](/guide/drivers/official/mysql#errors) and [MariaDB driver](/guide/drivers/official/mariadb#errors).
- **SQL Server** reports the error number as the code (`"2627"` for a duplicate key, the number SQL Server's tools show). `as_any()` downcasts to `kiseri_mssql::MssqlError`, whose `state()` and `class()` give the state and the severity. Error 547 is both a foreign key and a check failure, so the kind comes from the word in the message, and the constraint and table are read from the message too. The message of a duplicate key names the colliding value, so `MssqlError` cuts that sentence. See [SQL Server driver](/guide/drivers/official/mssql#errors).
- **ClickHouse** reports its error number as the code (`"60"` for a table that does not exist). `as_any()` downcasts to `kiseri_clickhouse::ClickhouseError`. It has no unique or foreign key constraints, so those two kinds never occur. The message of a failed check prints the row, and the driver cuts that part. See [ClickHouse driver](/guide/drivers/official/clickhouse#errors).
- **Postgres** takes the code, constraint, and table from the server's error response. `as_any()` downcasts to `kiseri_postgres::PostgresError`, and its `db_error()` gives the rest of the server's fields: the detail, the hint, the column, and the schema. The error's own text (`Display` and `Debug`) leaves out the detail and the hint, because for a unique or foreign key violation the detail names the row's values (`Key (name)=(Gryffindor) already exists`). The message itself can still quote a value the server failed to parse, so treat database error text as sensitive when you log it or return it to a client.

```rust
use kiseri_postgres::PostgresDialect;
use kiseri::{DatabaseErrorKind, Error, Kiseri};
use kiseri_postgres::{PostgresDriver, PostgresError};

let driver = PostgresDriver::connect("postgres://hermione:crookshanks@db.example.com:5432/hogwarts")?;
run_statement(&driver, "create table house (id int4 primary key, name text not null unique)").await?;
let db = Kiseri::new(PostgresDialect::new(driver));

db.insert_into("house").values([("id", 1.into()), ("name", "Gryffindor".into())]).execute_result().await?;
let error = db
    .insert_into("house")
    .values([("id", 2.into()), ("name", "Gryffindor".into())])
    .execute_result()
    .await
    .unwrap_err();
if let Error::Database(error) = &error {
    assert_eq!(error.kind(), DatabaseErrorKind::UniqueViolation);
    println!("{:?} {:?} {:?}", error.code(), error.constraint(), error.table());
    println!("{}", error.message());
    let server = error.as_any().downcast_ref::<PostgresError>().unwrap();
    println!("{:?}", server.db_error().detail());
}
```

```text
Some("23505") Some("house_name_key") Some("house")
duplicate key value violates unique constraint "house_name_key"
Some("Key (name)=(Gryffindor) already exists.")
```

A query that Postgres cancels (SQLSTATE `57014`) is `Error::Cancelled`, not `Error::Database`, whoever asked for the cancel. A statement that MySQL interrupts (error 1317, from `KILL QUERY`, or 3024, from `max_execution_time`) is `Error::Cancelled` too, and so is a statement that SQL Server kills (error 596) or ClickHouse cancels (error 394).
