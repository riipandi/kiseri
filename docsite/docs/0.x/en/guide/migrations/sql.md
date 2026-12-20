---
title: SQL migrations
description: Write a migration as a SQL file, with up and down sections, markers for statements that hold semicolons, and a marker to run outside a transaction.
---

# SQL migrations

A SQL migration is a file named `<version>_<name>.sql` (see [name and order](/guide/migrations#name-and-order)) with an up section and an optional down section. This page covers the markers, how a file splits into statements, and the statements that cannot run inside a transaction.

## File format

A SQL file has an up section and an optional down section, each opened by a comment marker that starts in the first column. Markers are lowercase and kebab-case:

```sql
-- +kiseri-up
create table house (
    id integer primary key,
    name text not null unique
);

-- +kiseri-down
drop table house;
```

A section holds any number of statements. Outside a block, a statement ends at a line whose last word before a `--` comment ends with `;`. Each statement is sent to the database on its own, because Postgres prepares one statement at a time. A file with no `-- +kiseri-up` marker, a marker the parser does not know, or a block that never closes is an error that names the file and the line. Goose's spelling (`-- +kiseri Up`, in any case) is an error too, and the message names the marker to use instead: ``use `-- +kiseri-up` instead of `-- +kiseri Up` ``.

| Marker | Meaning |
| --- | --- |
| `-- +kiseri-up` | Starts the statements that apply the migration. Required |
| `-- +kiseri-down` | Starts the statements that undo it. Without it the migration cannot be rolled back |
| `-- +kiseri-no-transaction` | Runs the migration outside a transaction. [Below](#statements-that-cannot-run-in-a-transaction) |
| `-- +kiseri-statement-begin` and `-- +kiseri-statement-end` | Wrap one statement that holds semicolons, such as a Postgres function |

## Statements that hold semicolons

The scan works by line. A line that ends a string literal or a `$$` body with `;` would end the statement early, so put such a statement between `-- +kiseri-statement-begin` and `-- +kiseri-statement-end`:

```sql
-- +kiseri-up
-- +kiseri-statement-begin
create function house_count() returns bigint as $$
begin
    return (select count(*) from house);
end;
$$ language plpgsql;
-- +kiseri-statement-end

-- +kiseri-down
drop function house_count();
```

## Statements that cannot run in a transaction

Some statements refuse to run inside a transaction. Postgres `create index concurrently`, which builds an index without blocking writes, is the usual one. Put `-- +kiseri-no-transaction` first in the SQL file, or `pub const TRANSACTION: bool = false;` in a Rust file:

```sql
-- +kiseri-no-transaction
-- +kiseri-up
create index concurrently wizard_names_idx on wizard (last_name, first_name);

-- +kiseri-down
drop index concurrently wizard_names_idx;
```

Such a migration runs on its own. If it fails part-way, its earlier statements stay, and no row is written, so keep these migrations to one statement each. MySQL runs every migration this way: see [Databases that cannot roll back DDL](/guide/migrations#databases-that-cannot-roll-back-ddl).

## Where to go next

- [Rust migrations](/guide/migrations/rust) are the other kind, and `pub const TRANSACTION: bool = false;` is their form of `-- +kiseri-no-transaction`.
- [Running migrations](/guide/migrations/running) applies the files, from a terminal or from your code.
