---
title: Introduction
description: What kiseri is, who it is for, and where the project stands.
---

# Introduction

Kiseri is a SQL query builder for Rust. You build a query with method chains, kiseri turns it into a tree, and a dialect compiles that tree to SQL with bound parameters. There is no ORM and there are no hidden queries: the SQL you get is the SQL you asked for.

:::warning Status
Kiseri is an early scaffold. The crates are published names with no API yet, and nothing on this site describes working code unless it says so. Pages and features that are not built are marked **Planned**.
:::

## Who it is for

- Rust developers who want to write SQL-shaped queries without string concatenation and without an ORM.
- Teams that know [Kysely](https://github.com/kysely-org/kysely) and want the same mental model in a Rust service.
- Projects that target more than one database, such as SQLite or Turso locally and Postgres in production, and need one query to compile for each.

## Principles

- **Kysely first.** Kysely's API names and behavior are the default. A difference has a reason, and the reason is written down.
- **SQL stays visible.** Every query can be compiled and inspected without a database. There are no implicit queries, lazy loading, or identity maps.
- **Safe by construction.** Values are always bound as parameters and identifiers are always quoted. Raw SQL is available, and its name says so.
- **Dialects are plugins, not forks.** One query tree compiles to SQLite, Turso, and Postgres. Adding a driver never means copying the compiler.
- **Untyped works, typed is opt-in.** The dynamic builder is complete on its own. A typed layer generated from the schema comes later and builds the same queries.

## What it will not do

- It is not an ORM: no relations, change tracking, or model lifecycles.
- It does not check handwritten SQL strings at compile time. [SQLx](https://github.com/transact-rs/sqlx) already does this well.
- It does not target database servers other than SQLite, Turso, and Postgres until those three are complete.

## Where it comes from

Kiseri's design is inspired by [Kysely](https://github.com/kysely-org/kysely) by Sami Koskimäki and contributors (MIT). It also borrows ideas from [SQLx](https://github.com/transact-rs/sqlx) and [Laravel for Rust](https://github.com/laravel/rust-framework).

## Next

- [Installation](/guide/installation) lists the CLI install channels and the crates.
- [Planned API](/guide/planned-api) shows the shape the builder is aiming for.
- [Roadmap](/guide/roadmap) lists what comes first.
