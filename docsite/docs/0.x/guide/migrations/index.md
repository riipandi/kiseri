---
title: Migrations
description: What a migration is in Kiseri, how migration files are named and ordered, and which page covers writing them and which covers running them.
---

# Migrations

:::warning Unreleased
Migrations work in the repository on SQLite and Postgres. Nothing is released yet: the crates on crates.io (0.0.0) have no API, so you need a [local checkout](/guide/installation#try-the-library). Names and signatures can change before v0.1.0. The [`kiseri` command](/guide/cli) runs the same migrations from a terminal, and your own code can run them with the `Migrator`.
:::

A migration is a change to the database, kept in a file and run once. Kiseri takes migrations as SQL files or Rust functions, applies the new ones in order, and records each in a table, so a database always knows which ones it has. This section is split by what you are doing.

| Page | Read it when |
| --- | --- |
| [SQL migrations](/guide/migrations/sql) | You write a migration as a SQL file: the markers, statements, and opting out of a transaction |
| [Rust migrations](/guide/migrations/rust) | A migration needs code, or you want to embed the folder into your binary with `migrations!` |
| [Running migrations](/guide/migrations/running) | You apply, roll back, or inspect migrations, from the `kiseri` command or from your code, and want the checks, errors, and the migration table |

## Name and order

A migration file is `<version>_<name>.sql` or `<version>_<name>.rs`. The version is the digits before the first `_`, a whole number of at least 1. Migrations run in the numeric order of their versions, not the alphabetical order of their names.

```text
migrations/
  00000001_create_house_table.sql
  00000002_create_wizard_table.sql
  00000003_sort_the_first_years.rs
```

Two styles work, and a set uses one of them. A sequence uses eight digits (`00000001`), and a timestamp uses UTC `YYYYMMDDHHMMSS` (`20261213120000_add_wand_column.sql`). Files are ordered by their number. A set that holds both a sequence number and a timestamp is an error that names a file of each kind: a timestamp file made on a branch would otherwise sort around the sequence. `kiseri migration:fix` renumbers timestamp files into the sequence. Two files with the same version are an error that names both.

The name without its extension (`00000001_create_house_table`) is what the database records.

## Transactions

Each migration runs in its own transaction, and the row that records it is written in that same transaction. A migration that fails leaves no changes and no row, and the migrations before it keep theirs. This holds on SQLite and Postgres, which both roll DDL back.

A statement that Postgres refuses inside a transaction has its own marker: see [Statements that cannot run in a transaction](/guide/migrations/sql#statements-that-cannot-run-in-a-transaction). A Rust migration does the same with `pub const TRANSACTION: bool = false;`.

## Where to go next

- [The `kiseri` command](/guide/cli) runs, rolls back, and inspects migrations from a terminal.
- [Schema builders](/guide/schema) are what a Rust migration calls.
- [Transactions](/guide/transactions) explains the pinned connection a run uses.
