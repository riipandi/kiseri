---
title: FAQ
description: "Common questions about Kiseri: method names, date and time types, database versions, runtimes, licensing, and what is planned."
outline: false
---

# FAQ

<details id="why-and_where-and-not-where">
<summary>Why <code>and_where</code> and not <code>where</code>?</summary>

`where` is a Rust keyword, so a method cannot take Kysely's name. `and_where` also says what a second call does: each call joins the previous filter with `and`. There are three forms:

- `and_where(column, op, value)` compares a column with a bound value.
- `and_where_ref(column, op, other_column)` compares two columns.
- `and_where_expr(|eb| …)` takes any expression, which is how you write `or` (`eb.or(…)`).

There is no `or_where`. The SQL is the same as Kysely's. See [filtering](/guide/query-builder).

</details>

<details id="why-jiff-for-dates-and-times">
<summary>Why <code>jiff</code> for dates and times?</summary>

`jiff` keeps the distinctions SQL makes: `civil::Date`, `civil::Time`, and `civil::DateTime` for values without a time zone (`date`, `time`, `timestamp`), and `Timestamp` for an instant (`timestamptz` on Postgres). Each type binds to its own column type, so a wall-clock time never turns into an instant by accident.

The types sit behind the `jiff` feature, which is off by default. `chrono` and `time` are not supported today; open an issue if you need one of them.

</details>

<details id="what-database-versions-are-supported">
<summary>What database versions are supported?</summary>

| Database | Minimum | Tested |
| --- | --- | --- |
| PostgreSQL | 17 | 17, 18, and 19 |
| MySQL | 8.4 | 8.4 and 9.7 |
| SQLite | None: the driver bundles SQLite 3.55.0 | 3.55.0 |
| DuckDB | 2.0: the driver bundles DuckDB 2.0.1 | 2.0.1 |
| SQL Server | 2022 | 2022 and 2025 |
| ClickHouse | 26.3 | 26.3 and 26.8 |

`rusqlite` builds SQLite into your binary, so the system's SQLite does not matter. [Limitations](/guide/limitations#supported-database-versions) has the details for each database.

</details>

<details id="is-kiseri-an-orm">
<summary>Is Kiseri an ORM?</summary>

No. It builds SQL from method chains and runs it. There are no relations, change tracking, or lazy loading, and no query runs that you did not write. See the [introduction](/guide/introduction).

</details>

<details id="can-i-see-the-sql-a-query-produces">
<summary>Can I see the SQL a query produces?</summary>

Yes. Every builder has `compile()`, which returns the SQL text and its bound parameters without touching a database.

</details>

<details id="does-kiseri-check-my-sql-at-compile-time-like-sqlx">
<summary>Does Kiseri check my SQL at compile time, like SQLx?</summary>

Not handwritten SQL. The optional [typed layer](/guide/typed-queries) checks a filter's value type and a join through `#[derive(Table)]`, and `kiseri schema:generate` writes those structs from your database.

</details>

<details id="which-async-runtime-do-i-need">
<summary>Which async runtime do I need?</summary>

SQLite and DuckDB need none: each connection runs on a thread of its own, and any executor works. Postgres runs on tokio by default, or smol, or any runtime that implements the `Runtime` trait. The libSQL, MySQL, SQL Server, and ClickHouse drivers run on tokio only. See [official drivers](/guide/drivers/official).

</details>

<details id="which-release-added-which-database">
<summary>Which release added which database?</summary>

Turso and libSQL arrived in v0.2.0, MySQL in v0.3.0, MariaDB in v0.4.0, DuckDB in v0.6.0, SQL Server in v0.7.0, [Neon](/guide/drivers/official/neon) in v0.8.0, and [ClickHouse](/guide/drivers/official/clickhouse) in v0.9.0. No other database is scheduled.

</details>

<details id="is-kiseri-released">
<summary>Is Kiseri released?</summary>

Yes. v0.11.0 is the latest release, and it is on crates.io ([installation](/guide/installation)). Kiseri is in early, active development: it is usable, and its tests run against real SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, SQL Server, and ClickHouse databases, but it has not been proven in production yet. There is no backward compatibility before 1.0: a release that changes the API raises the minor number and removes the old API.

</details>

<details id="can-i-use-kiseri-in-a-commercial-or-closed-source-project">
<summary>Can I use Kiseri in a commercial or closed-source project?</summary>

Yes. Kiseri is licensed `MIT OR Apache-2.0`, so you pick either license, and either one allows commercial and closed-source use when you follow its terms: keep the copyright and license notice when you distribute the code. Every crate on crates.io carries both license files. A contribution you send is licensed the same way, under both licenses and with no added terms, as the [README](https://github.com/riipandi/kiseri#license) says.

Contributions are welcome and encouraged. I dual-license Kiseri under MIT and Apache 2.0 for maximum flexibility and compatibility with the various licenses of the database drivers it binds to.

</details>
