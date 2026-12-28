---
title: Kiseri and hand-written SQL
description: How Kiseri compares with SQL strings written by hand on rusqlite and tokio-postgres, side by side on the same query, and when hand-written SQL is the better choice.
---

# Kiseri and hand-written SQL

The simplest alternative to a query builder is no builder: you write SQL strings and run them on the database driver, `rusqlite` for SQLite or `tokio-postgres` for Postgres. Kiseri's SQLite and Postgres drivers run on those same two crates, so this page compares the layer Kiseri adds on top of them. The [overview](/guide/comparison/) covers the other options.

Kiseri's side describes v0.10.0. Checked against `rusqlite` 0.44.0 and `tokio-postgres` 0.7.19, the versions in Kiseri's lockfile, on 2026-12-14 (see [Sources](#sources)). Every snippet on this page was compiled and run against an in-memory SQLite database and a Postgres 18 server, and the Kiseri snippets again against v0.2.0 on 2026-12-18. Anything about the two crates that their docs or source do not confirm is left out.

## One query, written both ways

The example is a search with two optional filters: a house, and a minimum year. It runs against this table, and orders by last name:

```sql
create table wizard (
  id integer primary key,
  first_name text not null,
  last_name text not null,
  house text not null,
  year integer not null
);
```

### By hand on SQLite

The SQL grows as the filters arrive, and each value goes into a list of parameters, never into the text. `where 1 = 1` lets every filter start with `and`:

```rust
use rusqlite::{Connection, params_from_iter, types::Value};

fn search(
    conn: &Connection,
    house: Option<&str>,
    min_year: Option<i64>,
) -> rusqlite::Result<Vec<(String, String)>> {
    let mut sql = String::from("select first_name, last_name from wizard where 1 = 1");
    let mut params: Vec<Value> = Vec::new();
    if let Some(house) = house {
        sql.push_str(" and house = ?");
        params.push(house.to_owned().into());
    }
    if let Some(min_year) = min_year {
        sql.push_str(" and year >= ?");
        params.push(min_year.into());
    }
    sql.push_str(" order by last_name");

    let mut statement = conn.prepare(&sql)?;
    statement
        .query_map(params_from_iter(params), |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect()
}
```

### By hand on Postgres

Postgres numbers its placeholders, so the code counts the parameters as it pushes them. `tokio-postgres` takes the parameters as a slice of `&(dyn ToSql + Sync)`, and each Rust type must match the column type. `year` is an `integer`, so the minimum year is an `i32` here. An `i64` fails with `error serializing parameter 0`:

```rust
use tokio_postgres::types::ToSql;

async fn search(
    client: &tokio_postgres::Client,
    house: Option<&str>,
    min_year: Option<i32>,
) -> Result<Vec<(String, String)>, tokio_postgres::Error> {
    let mut sql = String::from("select first_name, last_name from wizard where true");
    let mut params: Vec<&(dyn ToSql + Sync)> = Vec::new();
    if let Some(house) = &house {
        params.push(house);
        sql.push_str(&format!(" and house = ${}", params.len()));
    }
    if let Some(min_year) = &min_year {
        params.push(min_year);
        sql.push_str(&format!(" and year >= ${}", params.len()));
    }
    sql.push_str(" order by last_name");

    let rows = client.query(&sql, &params).await?;
    Ok(rows.iter().map(|row| (row.get(0), row.get(1))).collect())
}
```

### With Kiseri

One function serves both databases. `Kiseri` holds the dialect, and the dialect decides the placeholder and the quoting. Each `and_where` adds an `and` condition ([why that name](/guide/query-builder#why-and_where)), and the value is bound:

```rust
use kiseri::{FromRow, Kiseri};

#[derive(Debug, FromRow)]
struct Wizard {
    first_name: String,
    last_name: String,
}

async fn search(
    db: &Kiseri,
    house: Option<&str>,
    min_year: Option<i64>,
) -> kiseri::Result<Vec<Wizard>> {
    let mut query = db
        .select_from("wizard")
        .select(["first_name", "last_name"])
        .order_by("last_name");
    if let Some(house) = house {
        query = query.and_where("house", "=", house);
    }
    if let Some(min_year) = min_year {
        query = query.and_where("year", ">=", min_year);
    }
    query.execute_as::<Wizard>().await
}
```

The struct needs the `macros` feature of `kiseri` for `#[derive(FromRow)]`. Without it, `execute` returns rows and you read each column with `row.get::<T>("name")`.

With a house of `Gryffindor` and a minimum year of 5, the query compiles to this on each dialect, and the values travel apart from the text:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;
use kiseri_sqlite::SqliteDialect;

fn show_sql() -> kiseri::Result<()> {
    for db in [
        Kiseri::new(SqliteDialect::compile_only()),
        Kiseri::new(PostgresDialect::compile_only()),
    ] {
        let query = db
            .select_from("wizard")
            .select(["first_name", "last_name"])
            .and_where("house", "=", "Gryffindor")
            .and_where("year", ">=", 5)
            .order_by("last_name")
            .compile()?;
        println!("{} {:?}", query.sql, query.parameters);
    }
    Ok(())
}
```

```text
select "first_name", "last_name" from "wizard" where "house" = ? and "year" >= ? order by "last_name" [Text("Gryffindor"), I64(5)]
select "first_name", "last_name" from "wizard" where "house" = $1 and "year" >= $2 order by "last_name" [Text("Gryffindor"), I64(5)]
```

Run against a table of five Hogwarts students, all three versions return Hermione Granger and Harry Potter for those two filters.

## Values and dynamic queries

Both ways bind values, and neither pastes them into the SQL. The difference is who keeps that rule.

- **By hand**, you append only fixed fragments of SQL to the string and push every value to the parameter list. The mistake that breaks it is `format!` with a value, and nothing stops it: a `String` is a valid SQL argument. A name cannot be a placeholder, so a column to sort by, taken from user input, needs a check against the columns you allow.
- **With Kiseri**, `and_where` takes the value and binds it, and a name is quoted. `sql::raw` accepts only a string literal, so text built at runtime does not compile until you wrap it in `AssertSqlSafe`, which is your promise that it holds nothing from a user. A quoted name can still select a column you did not mean to expose, so check a name from a user here too.

Keeping the placeholder count right is also on you by hand: `?` for SQLite is positional, and `$1`, `$2` for Postgres must match the order you pushed the values.

## Reading rows

- **`rusqlite`**: `row.get(0)?` returns a `Result`, and reads by index or by column name.
- **`tokio-postgres`**: `row.get` panics if the index is out of bounds or the value cannot convert to the type. `try_get` returns a `Result` instead.
- **Kiseri**: `row.get::<T>("name")` returns a `Result`, and an error names the column and the two types, never the value. `#[derive(FromRow)]` with `execute_as` and `stream_as` fills a struct, and the struct is the same on both databases.

By hand, a row type is yours to write once per driver, because a `rusqlite` row and a `tokio-postgres` row are different types.

## Transactions

On `rusqlite`, `Connection::transaction` needs `&mut Connection` and returns a `Transaction`. Its default behavior on drop is a rollback, so an early return with `?` undoes the work. Call `commit` to keep it:

```rust
use rusqlite::Connection;

fn sort_owls(conn: &mut Connection) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    tx.execute("insert into owl (name) values (?1)", ["Hedwig"])?;
    tx.execute("insert into owl (name) values (?1)", ["Errol"])?;
    tx.commit()
}
```

`tokio-postgres` works the same way with `client.transaction().await?` and `tx.commit().await`, and rolls the transaction back when it is dropped without a commit. It also needs `&mut Client`.

Kiseri takes a closure. `Ok` commits, and `Err` rolls back, so there is no commit call to forget:

```rust
use kiseri::{Error, Kiseri};

async fn sort_owls(db: &Kiseri) -> kiseri::Result<()> {
    db.transaction().execute(async |trx| {
        trx.insert_into("owl").values([("name", "Hedwig".into())]).execute_result().await?;
        trx.insert_into("owl").values([("name", "Errol".into())]).execute_result().await?;
        Ok::<_, Error>(())
    })
    .await
}
```

When you want to decide yourself when to commit or roll back, Kiseri has `start_transaction`, with savepoints and isolation levels: see [Transactions](/guide/transactions).

## Migrations

Neither `rusqlite` nor `tokio-postgres` has a migration feature. By hand, you keep the SQL files, record which ones ran, and write the runner, or you add a separate crate for it.

Kiseri ships a migrator. A migration is a SQL file with `-- +kiseri-up` and `-- +kiseri-down` sections, or a Rust function. The migrator applies the new ones in order, and each one runs in its own transaction with a checksum. It can roll back the last batch, the last N, or back to a named migration. The `kiseri` command line tool runs the same migrations. See [Migrations](/guide/migrations) and [the `kiseri` command](/guide/cli).

## Portability across SQLite and Postgres

| | By hand | Kiseri |
| --- | --- | --- |
| Placeholders | `?` on SQLite and `$1` on Postgres, written by you | Written by the dialect |
| Parameter types | Bound as Rust types. `tokio-postgres` needs the Rust type to match the column type | One `Value` type. The `i64` filter above ran against an `integer` column on both databases |
| Driver API | `rusqlite` is synchronous and `tokio-postgres` is async, with different row, transaction, and error types | One async API: `execute`, `transaction`, and `Error`. The SQLite driver needs no runtime; the Postgres driver runs on tokio or smol, or on a runtime you implement |
| Choosing the database | At compile time, by the crate you call | At runtime: `Kiseri::new` takes the dialect, and the same function ran on both databases above |
| SQL that only one database has | Write it as you like | The builder covers what it covers. `sql::raw` puts text into the query as written, and the text is yours to make portable |

The last row is the limit of portability on both sides. Kiseri changes the placeholders and the quoting, and it does not translate SQL that one database lacks.

## What you give up and what you gain

By choosing Kiseri over hand-written SQL, you give up:

- The SQL text in front of you. The query is a method chain, and you read the SQL with `compile()`.
- The most direct path to the driver. Features of `rusqlite` or `tokio-postgres` that Kiseri does not expose are out of reach through it.
- A stable API. Kiseri is at v0.10.0, and a release below 1.0 can change names and signatures. `rusqlite` and `tokio-postgres` have been published for longer.

You gain:

- Dynamic queries that stay a few lines each, with values bound for you.
- One code path for two databases, rows decoded into structs, and transactions that cannot forget to commit.
- Migrations, schema builders, and a CLI that the two driver crates do not have.
- A query that is data: an operation-node tree you can inspect, kept on the compiled query.

## When hand-written SQL is the better choice

Pick hand-written SQL when:

- You have a small, fixed set of queries and one database. A string and a few `?` placeholders are shorter than a builder, and nothing gets assembled at runtime.
- A query is mostly vendor-specific SQL. A long statement that leans on one database's features reads better as the SQL it is, and `sql::raw` is only a patch for one clause.
- You want the driver's own features and lifecycle. `rusqlite` has `prepare_cached`, and `tokio-postgres` has `Client::prepare`, so you hold the prepared statement yourself.
- You want the fewest dependencies, or a library that is already released. Hand-written SQL on those two crates adds nothing beyond them.
- You already have a code base of SQL strings. Moving it to a builder is work that may not pay back.

Pick Kiseri when queries are assembled at runtime from optional parts, when one code path should run on SQLite and Postgres, or when you want transactions, migrations, and a CLI that come with the builder.

## Sources

Checked on 2026-12-14:

- `rusqlite` 0.44.0: [crates.io](https://crates.io/crates/rusqlite), the [docs](https://docs.rs/rusqlite/0.44.0/rusqlite/), and its source for `Connection::transaction`, `DropBehavior`, `prepare_cached`, `params_from_iter`, and `Row::get`.
- `tokio-postgres` 0.7.19: [crates.io](https://crates.io/crates/tokio-postgres), the [docs](https://docs.rs/tokio-postgres/0.7.19/tokio_postgres/), and its source for `Client::transaction`, `Transaction`, `Client::prepare`, and `Row::get` and `Row::try_get`. Neither crate's source has a migration feature.
- The `i32` and `i64` parameter failure on Postgres was reproduced against a Postgres 18 server.

The Kiseri side comes from the repository on 2026-12-18: the [query builder](/guide/query-builder), [running queries](/guide/running-queries), [transactions](/guide/transactions), [migrations](/guide/migrations), and [drivers](/guide/drivers) guides, and the project's own plans, which are listed on the [roadmap](/guide/roadmap) and can change before anything ships.
