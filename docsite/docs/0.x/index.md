---
pageType: home
title: Kiseri
titleSuffix: A runtime-agnostic, database-agnostic SQL query builder for Rust

hero:
  name: Kiseri
  text: SQL you can read, built from Rust
  tagline: A runtime-agnostic, database-agnostic SQL query builder for Rust. Build queries with method chains, run them on SQLite or Postgres, and read the rows into your own types. No ORM, no hidden queries.
  actions:
    - theme: brand
      text: Get started
      link: /guide/introduction
    - theme: alt
      text: GitHub
      link: https://github.com/riipandi/kiseri

features:
  - title: A builder in the shape of SQL
    status: Unreleased
    details: Method chains that read like the query they produce. Familiar if you have used Kysely.
  - title: SQLite and Postgres
    status: Unreleased
    details: One query tree, compiled by a dialect and run by a driver, with transactions, streams, and cancellation. Rows decode into your structs with FromRow. Turso comes after SQLite and Postgres are complete.
  - title: Bound values, quoted names
    status: Unreleased
    details: Values are always sent as parameters and identifiers are always quoted. Raw SQL is available, and its name says so.
  - title: Schema builders and migrations
    status: Unreleased
    details: Create and alter tables from Rust, then run migrations from SQL files or from Rust code, in batches with checksums, with the same migrator behind both.
  - title: SQL stays visible
    status: Unreleased
    details: Every query compiles to text you can inspect without a database. There is no lazy loading and no identity map.
  - title: The kiseri command
    status: Unreleased
    details: Run and roll back migrations, seed a database, create or drop it, and run one-off queries from the terminal. Configured by kiseri.toml and DATABASE_URL, and a project that embeds Rust migrations can add the same commands to its own CLI.
---
