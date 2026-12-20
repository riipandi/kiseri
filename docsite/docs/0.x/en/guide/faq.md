---
title: FAQ
description: "Common questions about Kiseri: method names, date and time types, database versions, runtimes, licensing, and what is planned."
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
| MySQL | 8.4 | 8.4 and 9.7 (from v0.3.0) |
| SQLite | None: the driver bundles SQLite 3.55.0 | 3.55.0 |

`rusqlite` builds SQLite into your binary, so the system's SQLite does not matter. [Limitations](/guide/limitations#supported-database-versions) has the details for each database.

## Is Kiseri an ORM?

No. It builds SQL from method chains and runs it. There are no relations, change tracking, or lazy loading, and no query runs that you did not write. See the [introduction](/guide/introduction).

## Can I see the SQL a query produces?

Yes. Every builder has `compile()`, which returns the SQL text and its bound parameters without touching a database.

## Does Kiseri check my SQL at compile time, like SQLx?

Not handwritten SQL. The optional [typed layer](/guide/typed-queries) checks a filter's value type and a join through `#[derive(Table)]`, and `kiseri schema:generate` writes those structs from your database.

## Which async runtime do I need?

SQLite needs none: its connection runs on a thread of its own, and any executor works. Postgres runs on tokio by default, or smol, or any runtime that implements the `Runtime` trait. The libSQL and MySQL drivers run on tokio only. See [official drivers](/guide/drivers/official).

## When do MariaDB and other databases arrive?

Turso and libSQL arrived in v0.2.0, and MySQL ships in v0.3.0. MariaDB is planned for v0.4.0, then DuckDB, MSSQL, ClickHouse, and Neon. The [roadmap](/guide/roadmap#database-support) lists the release each one targets.

## Is Kiseri released?

Yes. v0.2.0 is the latest release, and it is on crates.io ([installation](/guide/installation)). Kiseri is in early, active development: it is usable, and its tests run against real SQLite, Postgres, Turso, and libSQL databases, but it has not been proven in production yet. Below 1.0, a release that changes the API raises the minor number.

## Can I use Kiseri in a commercial or closed-source project?

Yes. Kiseri is licensed `MIT OR Apache-2.0`, so you pick either license, and either one allows commercial and closed-source use when you follow its terms: keep the copyright and license notice when you distribute the code. Every crate on crates.io carries both license files. A contribution you send is licensed the same way, under both licenses and with no added terms, as the [README](https://github.com/riipandi/kiseri#license) says.

Contributions are welcome and encouraged. I dual-license Kiseri under MIT and Apache 2.0 for maximum flexibility and compatibility with the various licenses of the database drivers it binds to.
