---
title: Migrations
description: What a migration is in Kiseri, how migration files are named and ordered, and which page covers writing them and which covers running them.
---

# Migrations

The [`kiseri` command](/guide/cli) runs the same migrations from a terminal, and your own code can run them with the `Migrator`.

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

Each migration runs in its own transaction, and the row that records it is written in that same transaction. A migration that fails leaves no changes and no row, and the migrations before it keep theirs. This holds on SQLite, Postgres, SQL Server, and DuckDB, which all roll DDL back. On DuckDB the sequence behind a key is a schema object of its own, so a migration that creates one needs a `down` that drops it: see [DuckDB](/guide/drivers/official/duckdb#migrations). MySQL, MariaDB, and ClickHouse do not: see [Databases that cannot roll back DDL](#databases-that-cannot-roll-back-ddl).

A statement that Postgres refuses inside a transaction has its own marker: see [Statements that cannot run in a transaction](/guide/migrations/sql#statements-that-cannot-run-in-a-transaction). A Rust migration does the same with `pub const TRANSACTION: bool = false;`.

## Databases that cannot roll back DDL {#databases-that-cannot-roll-back-ddl}

MySQL and MariaDB commit each DDL statement (`create table`, `alter table`, `drop table`, and the rest) at once, and no transaction can undo it. So the migrator runs a migration on either with no transaction at all, and writes its row after the migration's statements have run. Three things follow:

- A migration with several statements is not atomic. If one fails, the statements before it stay applied, and no row is written.
- The next run starts the migration again from its first statement, and fails at the first one that already ran, with an error such as `Table 'owl' already exists`.
- A data statement in the migration is not rolled back either.

To recover from a migration that failed halfway:

1. Run `kiseri migration:status`. The migration is `pending`, because it has no row.
2. See what it left behind with `kiseri sql "show tables"`, and undo each statement that ran: `kiseri sql "drop table owl"`.
3. Fix the migration and run it again. Its checksum was never recorded, so editing the file is allowed.

To avoid the recovery, put one DDL statement in each migration, and write `create table if not exists` and `drop table if exists` so that running a migration again is harmless. A `down` section that fails halfway has the same problem, and its row stays.

ClickHouse has no transactions at all, so the same holds there. Its migration lock is a table that a killed run leaves behind: see [ClickHouse](/guide/drivers/official/clickhouse#migrations).

## Where to go next

- [The `kiseri` command](/guide/cli) runs, rolls back, and inspects migrations from a terminal.
- [Schema builders](/guide/schema) are what a Rust migration calls.
- [Transactions](/guide/transactions) explains the pinned connection a run uses.
