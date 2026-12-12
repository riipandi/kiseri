---
pageType: home
title: Kiseri
titleSuffix: A SQL query builder for Rust

hero:
  name: Kiseri
  text: SQL you can read, built from Rust
  tagline: A SQL query builder for Rust. Build queries with method chains, compile them for SQLite or Postgres, and get bound parameters. No ORM, no hidden queries.
  actions:
    - theme: brand
      text: Get started
      link: /guide/introduction
    - theme: alt
      text: GitHub
      link: https://github.com/riipandi/kiseri

features:
  - title: A builder in the shape of SQL
    status: Compile-only
    details: Method chains that read like the query they produce. Familiar if you have used Kysely.
  - title: SQLite and Postgres
    status: Compile-only
    details: One query tree, compiled by a dialect. Drivers come next, then Turso after SQLite and Postgres are complete.
  - title: Bound values, quoted names
    status: Compile-only
    details: Values are always sent as parameters and identifiers are always quoted. Raw SQL is available, and its name says so.
  - title: Migrations in SQL or Rust
    status: Planned
    details: Run migrations from SQL files or from Rust code, with the same migrator behind both.
  - title: SQL stays visible
    status: Compile-only
    details: Every query compiles to text you can inspect without a database. There is no lazy loading and no identity map.
  - title: The kiseri command
    status: Placeholder
    details: Install it with Homebrew, cargo-binstall, or cargo install. It prints its version and has no commands yet.
---
