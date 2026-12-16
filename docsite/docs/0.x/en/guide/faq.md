---
title: FAQ
description: "Common questions about Kiseri: method names, date and time types, database versions, runtimes, and what is planned."
---

# FAQ

## Why `and_where` and not `where`?

`where` is a Rust keyword, so a method cannot take Kysely's name. `and_where` also says what a second call does: each call joins the previous filter with `and`. There are three forms:

- `and_where(column, op, value)` compares a column with a bound value.
- `and_where_ref(column, op, other_column)` compares two columns.
- `and_where_expr(|eb| …)` takes any expression, which is how you write `or` (`eb.or(…)`).

There is no `or_where`. The SQL is the same as Kysely's. See [filtering](/guide/query-builder).

## Why `jiff` for dates and times?

`jiff` keeps the distinctions SQL makes: `civil::Date`, `civil::Time`, and `civil::DateTime` for values without a time zone (`date`, `time`, `timestamp`), and `Timestamp` for an instant (`timestamptz` on Postgres). Each type binds to its own column type, so a wall-clock time never turns into an instant by accident.

The types sit behind the `jiff` feature, which is off by default. `chrono` and `time` are not supported today; open an issue if you need one of them.

## What database versions are supported?

| Database | Minimum | Tested |
| --- | --- | --- |
| PostgreSQL | 17 | 17, 18, and 19 |
| SQLite | None: the driver bundles SQLite 3.55.0 | 3.55.0 |

`rusqlite` builds SQLite into your binary, so the system's SQLite does not matter. [Limitations](/guide/limitations#supported-database-versions) has the details for each database.

## Is Kiseri an ORM?

No. It builds SQL from method chains and runs it. There are no relations, change tracking, or lazy loading, and no query runs that you did not write. See the [introduction](/guide/introduction).

## Can I see the SQL a query produces?

Yes. Every builder has `compile()`, which returns the SQL text and its bound parameters without touching a database.

## Does Kiseri check my SQL at compile time, like SQLx?

Not handwritten SQL. The optional [typed layer](/guide/typed-queries) checks a filter's value type and a join through `#[derive(Table)]`, and `kiseri schema:generate` writes those structs from your database.

## Which async runtime do I need?

SQLite needs none: its connection runs on a thread of its own, and any executor works. Postgres runs on tokio by default, or smol, or any runtime that implements the `Runtime` trait. See [official drivers](/guide/drivers/official).

## When do MySQL, MariaDB, and other databases arrive?

Turso and libSQL are planned for v0.2.0, MySQL and MariaDB for v0.3.0, then DuckDB, MSSQL, ClickHouse, and Neon. The [roadmap](/guide/roadmap#database-support) lists the release each one targets.

## Is Kiseri released?

Not yet. v0.1.0 is the first release; until then, use a local checkout of the repository ([installation](/guide/installation)).
