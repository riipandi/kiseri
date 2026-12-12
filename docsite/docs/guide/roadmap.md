---
title: Roadmap
description: What kiseri builds first, in order.
---

# Roadmap

The order is the order of work, and each step builds on the one before it. Step 1 has landed in the repository and is not released yet; the rest is planned.

1. **The query tree and the SQL compilers.** Done, unreleased. The tree that every builder produces, and the compilers for SQLite and Postgres, tested against a reference set of expected SQL for each dialect. See the [query builder](/guide/query-builder).
2. **Running queries.** Next. Drivers, transactions, and decoding rows into your types.
3. **Schema builders and migrations.** Create and alter tables from Rust, and run migrations from SQL files or from Rust code.
4. **The `kiseri` command.** Migrations, seeds, and one-off queries from the terminal.
5. **A wider query surface.** CTEs, `on_conflict`, window functions, JSON helpers, and plugins.
6. **An optional typed layer.** Generated from your database schema, building the same queries as the untyped builder.

Follow progress in the [repository](https://github.com/riipandi/kiseri) and its [changelog](https://github.com/riipandi/kiseri/blob/main/CHANGELOG.md).
