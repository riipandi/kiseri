---
title: A transaction you end yourself
description: Start a transaction with start_transaction and end it with commit or rollback, use savepoints, and set the isolation level and access mode.
---

# A transaction you end yourself

The snippets use the `wizard` and `owl` tables and the `db` from [the setup on the overview](/guide/transactions), and run inside an `async fn` that returns `kiseri::Result<()>`.

`start_transaction` returns a builder. Set an isolation level or an access mode if you want one, and `execute` it to begin. You get a `ControlledTransaction` that you commit or roll back.

```rust
let trx = db.start_transaction().execute().await?;
trx.insert_into("owl").values([("name", "Pigwidgeon".into())]).execute_result().await?;
trx.savepoint("after_pigwidgeon").await?;
trx.insert_into("owl").values([("name", "Errol".into())]).execute_result().await?;
trx.rollback_to_savepoint("after_pigwidgeon").await?;
trx.release_savepoint("after_pigwidgeon").await?;
trx.commit().await?;

let owls = db.select_from("owl").select(["name"]).order_by("id").execute().await?;
println!("{:?}", owls.iter().map(|owl| owl.get::<String>("name")).collect::<Vec<_>>());
println!("committed: {}", trx.is_committed());
let error = trx.select_from("owl").select_all().execute().await.unwrap_err();
println!("{error}");
```

```text
[Ok("Hedwig"), Ok("Pigwidgeon")]
committed: true
the transaction is already committed
```

| Method | What it does |
| --- | --- |
| `commit()` | Commits and gives the connection back |
| `rollback()` | Rolls back and gives the connection back, even when the rollback itself fails |
| `savepoint(name)` | Creates a savepoint. The name is quoted as an identifier, so it cannot carry SQL. DuckDB has no savepoints, so on it this and the two methods below fail with `Error::UnsupportedClause` before any SQL. SQL Server writes `save transaction`: see [Savepoints](/guide/drivers/official/mssql#savepoints) |
| `rollback_to_savepoint(name)` | Undoes what happened after the savepoint and keeps the savepoint |
| `release_savepoint(name)` | Drops the savepoint and keeps the changes made since |
| `is_committed()`, `is_rolled_back()` | Where the transaction is. `is_rolled_back` is also true after the database aborted it |

After `commit`, the transaction accepts no queries: they return `Error::TransactionCommitted`. After `rollback`, or after the database ended the transaction itself, they return `Error::TransactionAborted`. If the database rolled back when you asked it to commit, `commit` returns `Error::TransactionAborted` too. Any other commit failure leaves the transaction active, so you can still roll it back.

## Isolation level and access mode (Postgres, MySQL, and SQL Server) {#isolation-level-and-access-mode-postgres-mysql-and-sql-server}

`set_isolation_level` takes an `IsolationLevel` (`ReadUncommitted`, `ReadCommitted`, `RepeatableRead`, `Serializable`, or `Snapshot`), and `set_access_mode` takes an `AccessMode` (`ReadOnly` or `ReadWrite`). On Postgres they start the transaction with `start transaction isolation level .. read only`. On MySQL the driver sends `set transaction isolation level .., read only` and then `begin`. Neither has a `Snapshot` level: Postgres answers with a syntax error, and the MySQL driver refuses it before it sends anything. On SQL Server the driver sends the isolation level on every `begin` (read committed when you set none) and puts it back afterwards, and ignores the access mode. SQLite ignores both settings and begins a plain transaction. DuckDB has no isolation levels, so a transaction that sets one fails with `Error::UnsupportedClause` before it begins; it applies the access mode, with `begin transaction read only`.

This snippet runs on Postgres. It creates a `house` table first, with the same `run_statement` helper:

```rust
use kiseri_postgres::PostgresDialect;
use kiseri::{AccessMode, IsolationLevel, Kiseri};
use kiseri_postgres::PostgresDriver;

let driver = PostgresDriver::connect("postgres://hermione:crookshanks@db.example.com:5432/hogwarts")?;
run_statement(&driver, "create table house (id int4 primary key, name text not null unique)").await?;
let db = Kiseri::new(PostgresDialect::new(driver));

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
    .values([("id", 1.into()), ("name", "Ravenclaw".into())])
    .execute_result()
    .await
    .unwrap_err();
println!("{error}");
trx.rollback().await?;
```

```text
0 houses
database error: ERROR: cannot execute INSERT in a read-only transaction
```

After a failed statement, Postgres refuses every command in that transaction until it ends (SQLSTATE `25P02`), so roll back and start again. `is_rolled_back()` stays false until you do, because the transaction is still open on the server. On MySQL the same write fails with error 1792 (`Cannot execute statement in a READ ONLY transaction`), and the transaction stays usable.
