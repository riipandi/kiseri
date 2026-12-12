---
pageType: home
title: Kiseri
titleSuffix: A SQL query builder for Rust

hero:
  name: Kiseri
  text: SQL you can read, built from Rust
  tagline: Build queries with method chains, compile them for SQLite or Postgres, and get bound parameters. No ORM, no hidden queries. Early scaffold: there is no API to use yet.
  actions:
    - theme: brand
      text: Get started
      link: /guide/introduction
    - theme: alt
      text: GitHub
      link: https://github.com/riipandi/kiseri

features:
  - title: Builder in the shape of SQL
    details: Planned. Method chains that read like the query they produce, with the names and behavior of Kysely as the starting point.
    span: 4
  - title: SQLite and Postgres
    details: Planned. One query tree, compiled by a dialect. Turso comes after SQLite and Postgres are complete.
    span: 4
  - title: Bound values, quoted names
    details: Planned. Values are always sent as parameters and identifiers are always quoted. Raw SQL is available, and its name says so.
    span: 4
  - title: Migrations in SQL or Rust
    details: Planned. Run migrations from SQL files or from Rust code, with the same migrator behind both.
    span: 4
  - title: SQL stays visible
    details: Planned. Every query compiles to text you can inspect without a database. There is no lazy loading and no identity map.
    span: 4
  - title: A kiseri command
    details: Available as a placeholder. Install it with Homebrew, cargo-binstall, or cargo install. It prints its version and has no commands yet.
    span: 4
---
