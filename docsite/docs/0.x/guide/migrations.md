---
title: Migrations
description: Write migrations as SQL files or Rust functions, embed them with migrations!, run them with the Migrator in batches, roll them back, and read their status, on SQLite and Postgres.
---

# Migrations

:::warning Unreleased
Migrations work in the repository on SQLite and Postgres. Nothing is released yet: the crates on crates.io (0.0.0) have no API, so you need a [git dependency or a local checkout](/guide/installation#try-the-library). Names and signatures can change before v0.1.0. The [`kiseri` command](/guide/cli) runs the same migrations from a terminal, and your own code can run them with the `Migrator`.
:::

A migration is a change to the database, kept in a file and run once. Kiseri takes migrations as SQL files or Rust functions, applies the new ones in order, and records each in a table, so a database always knows which ones it has. This page covers the files, the `Migrator` that runs them, and what happens when one fails.

## Name and order

A migration file is `<version>_<name>.sql` or `<version>_<name>.rs`. The version is the digits before the first `_`, a whole number of at least 1. Migrations run in the numeric order of their versions, not the alphabetical order of their names.

```text
migrations/
  000001_create_house_table.sql
  000002_create_wizard_table.sql
  000003_sort_the_first_years.rs
```

Two styles work, and they can share a folder. A sequence uses six digits (`000001`), and a timestamp uses UTC `YYYYMMDDHHMMSS` (`20261213120000_add_wand_column.sql`). Because the order is numeric, every sequence number sorts before every timestamp. Two files with the same version are an error that names both.

The name without its extension (`000001_create_house_table`) is what the database records.

## SQL migrations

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

## Rust migrations

A Rust migration is a file that defines `up`, and optionally `down`, as async functions with this signature. It gets a `QueryCreator`, the handle that has the query builders and `schema()`, so a migration can create a table and fill it in the same file.

```rust
use kiseri::{QueryCreator, Result};

pub async fn up(db: &QueryCreator) -> Result<()> {
    db.insert_into("house")
        .values([("id", 1.into()), ("name", "Gryffindor".into())])
        .execute()
        .await?;
    db.insert_into("house")
        .values([("id", 2.into()), ("name", "Ravenclaw".into())])
        .execute()
        .await?;
    Ok(())
}

pub async fn down(db: &QueryCreator) -> Result<()> {
    db.delete_from("house").execute().await?;
    Ok(())
}
```

Add `pub const TRANSACTION: bool = false;` to run the migration outside a transaction. A Rust migration without `down` cannot be rolled back.

## Load the migrations

### Embed a folder with `migrations!`

`kiseri::migrations!("migrations")` reads the folder when your crate compiles and returns the migrations as a `Vec<Migration>`. It needs the `macros` feature of `kiseri`. Both kinds are embedded, so the binary carries its migrations and needs no files at run time.

```toml
[dependencies]
kiseri = { path = "../kiseri/crates/kiseri", features = ["macros"] }
```

The path is relative to the manifest of the crate that calls the macro. A file name that does not parse, two files with one version, and a Rust file without `up` are compile errors that name the file.

Add this `build.rs` next to `Cargo.toml`. It is required, not optional:

```rust
fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
```

Cargo rebuilds the crate when a file the macro embedded changes, so an edit to an existing migration is always noticed. A file added to the folder is a different matter: tracking a folder from inside a macro is still unstable in Rust, so without the `build.rs` line a new migration does not appear until the crate rebuilds for some other reason. The migration is silently missing, which is why the line is required.

Two runnable examples show this end to end: [`sqlite-embedded-sql-migrations`](https://github.com/riipandi/kiseri/tree/main/examples/sqlite-embedded-sql-migrations) for SQL files and [`sqlite-embedded-rust-migrations`](https://github.com/riipandi/kiseri/tree/main/examples/sqlite-embedded-rust-migrations) for Rust files with a SQL file beside them.

### Read SQL files at run time

`read_sql_dir` reads the `.sql` files of a folder when the program runs. It suits a tool that is not rebuilt for each migration. It ignores other files, such as a README, and returns an error for an `.rs` file, since a compiled program cannot load Rust code at run time. Use `migrations!` for a folder that holds Rust migrations.

```rust
use kiseri::migration::read_sql_dir;

let migrations = read_sql_dir("migrations")?;
```

### Build one by hand

`Migration::sql(file_name, text)` and `Migration::rust(file_name, source, up)` make a migration from text and functions you already hold, which is how a test builds one. Like the query builders, they never fail: a bad file name or a bad SQL file is kept, and the `Migrator` returns it before it runs anything.

## Run migrations

`Migrator::new(&db, migrations)` takes the database and the list. This program applies every pending migration in a batch, on SQLite:

```rust
use kiseri::Kiseri;
use kiseri_sqlite::SqliteDialect;
use kiseri::migration::Migrator;
use kiseri_sqlite::SqliteDriver;

#[tokio::main]
async fn main() -> kiseri::Result<()> {
    let db = Kiseri::new(SqliteDialect::new(SqliteDriver::open("hogwarts.db")?));

    let migrator = Migrator::new(&db, kiseri::migrations!("migrations"));
    let applied = migrator.migrate_to_latest().await?;
    println!("{} migrations applied", applied.len());
    Ok(())
}
```

For Postgres, build `db` from `PostgresDriver` and `PostgresDialect` as in [Drivers](/guide/drivers#postgres); the migrations and the `Migrator` stay the same.

Every operation returns the list of migrations it ran. Each `MigrationResult` has the migration's `name`, its `direction` (`Up` or `Down`), its `batch`, and how long it `duration` took. A run that has nothing to do returns an empty list.

| Method | What it does |
| --- | --- |
| `migrate_to_latest()` | Applies every pending migration, in version order, as one batch |
| `migrate_up()` | Applies the next pending migration, as a batch of its own |
| `migrate_down(n)` | Rolls back the last `n` applied migrations, newest first |
| `migrate_to(name)` | Goes up or down until `name` is the last one applied |
| `rollback_batch()` | Rolls back every migration of the last batch |
| `reset()` | Rolls back every applied migration |
| `status()` | Reads where each migration stands, and changes nothing |

### Batches and rollback

A batch is the set of migrations one run applied. Run `migrate_to_latest` on a database that is three migrations behind, and all three share batch 1. The next run that applies something is batch 2. `rollback_batch` undoes the newest batch whole, which is usually what you want after a deploy that went wrong.

```rust
let results = migrator.rollback_batch().await?;
println!("{} rolled back", results.len());
```

A migration is undone by its `down`. A rollback that reaches a migration with no `down` fails with `MigrationError::Irreversible` before anything runs, so a batch is never half undone.

### Status

`status()` lists every migration in version order with where it stands. It reads the database, creates no table, and takes no lock; a database that has never been migrated shows every migration as pending.

```rust
for status in migrator.status().await? {
    println!("{} {:?}", status.name, status.state);
}
```

```text
000001_create_house_table Pending
000002_create_wizard_table Pending
000003_sort_the_first_years Pending
```

After `migrate_to_latest` the states are `Applied`, and `batch` and `executed_at` hold the batch and the time it ran. The four states are:

| State | Meaning |
| --- | --- |
| `Applied` | It ran, and its file is unchanged |
| `Pending` | It has not run |
| `Changed` | It ran, but its file has changed since |
| `Missing` | It ran, but its file is gone |

### Hooks

Three hooks watch a run. They are plain functions that run on the task that runs the migrations, so start your own task if a hook needs to await something.

```rust
let migrator = Migrator::new(&db, kiseri::migrations!("migrations"))
    .on_migrating(|info| println!("running {} ({:?})", info.name, info.direction))
    .on_migrated(|result| println!("ran {} in batch {}", result.name, result.batch))
    .on_failed(|info, error| eprintln!("{} failed: {error}", info.name));
```

`on_migrating` and `on_failed` get a `MigrationInfo` (the name, the version, the direction, and the batch), and `on_migrated` gets the `MigrationResult`.

## Run migrations from a terminal

The [`kiseri` command](/guide/cli) drives the same `Migrator`, so a migration behaves the same from a terminal and from your code. Each command maps to one method, and each prints one line per migration that ran:

| Command | Method |
| --- | --- |
| `kiseri migration:run` | `migrate_to_latest()` |
| `kiseri migration:rollback` | `rollback_batch()`. `--step N` is `migrate_down(n)` and `--to <name>` is `migrate_to(name)` |
| `kiseri migration:reset` | `reset()` |
| `kiseri migration:status` | `status()`, printed as a table |

The command also writes migration files (`migration:create`, which picks a create-table or alter-table template from the name) and reads the folder with `read_sql_dir`. A folder that holds Rust migrations goes to a binary of yours that calls `kiseri_cli::run`: see [Rust migrations in the CLI guide](/guide/cli#rust-migrations).

## Transactions

Each migration runs in its own transaction, and the row that records it is written in that same transaction. A migration that fails leaves no changes and no row, and the migrations before it keep theirs. This holds on SQLite and Postgres, which both roll DDL back.

### Statements that cannot run in a transaction

Some statements refuse to run inside a transaction. Postgres `create index concurrently`, which builds an index without blocking writes, is the usual one. Put `-- +kiseri-no-transaction` first in the SQL file, or `pub const TRANSACTION: bool = false;` in a Rust file:

```sql
-- +kiseri-no-transaction
-- +kiseri-up
create index concurrently wizard_names_idx on wizard (last_name, first_name);

-- +kiseri-down
drop index concurrently wizard_names_idx;
```

Such a migration runs on its own. If it fails part-way, its earlier statements stay, and no row is written, so keep these migrations to one statement each.

## Checks before a run

Before a run changes anything, the `Migrator` compares the list you gave it with the table. A problem stops the run and names the migration:

| Check | Error | Override |
| --- | --- | --- |
| An applied migration's file has changed. Kiseri stores a SHA-256 checksum of the file text | `ChecksumMismatch` | `.ignore_checksum(true)`, for an emergency fix of a migration that already ran |
| A pending migration has a lower version than one already applied | `OutOfOrder` | `.allow_unordered(true)`, which runs it in version order in a new batch |
| An applied migration has no file in the list | `Missing` | Restore the file |
| A rollback reaches a migration with no `down` | `Irreversible` | Write the `down` |
| Two files share a version, a file name or a SQL file does not parse | `DuplicateVersion`, `InvalidName`, `Parse` | Fix the file |

`migrate_to` also returns `NotFound` for a name that is neither applied nor pending.

## Errors

A failed operation returns `Error::Migration`, which holds a `MigrationError`. When a migration itself fails, the variant is `Failed`. It names the migration, says whether it was going up or down, carries the database's error as `cause`, and lists the migrations that finished before it in `completed`.

```rust
use kiseri::Error;
use kiseri::migration::MigrationError;

match migrator.migrate_to_latest().await {
    Ok(results) => println!("{} applied", results.len()),
    Err(Error::Migration(error)) => match &*error {
        MigrationError::Failed { migration, completed, cause, .. } => {
            println!("{migration} failed after {} migrations: {cause}", completed.len());
        }
        other => println!("{other}"),
    },
    Err(other) => return Err(other),
}
```

```text
000001_create_house_table failed after 0 migrations: database error: no such table: spell_book (code 1)
```

When a migration's file changes after it ran, the message shows both checksums:

```text
migration error: migration `000001_create_house_table` was applied with checksum 5a715d3b... but its file is now 83e64dcb...
```

## Two runs at once

Two copies of an application that migrate on start, such as a rolling deploy, must not apply the same migration twice. Every operation holds one connection for its whole run and takes a lock on it first.

- **Postgres** takes an advisory lock. A second migrator polls for it, waiting 100 ms between tries, and gives up after an hour with `MigrationError::LockTimeout`, which says how long it waited. When the first one ends, the second finds nothing left to do. Polling, rather than one blocking call, keeps a waiting migrator from deadlocking the other one when it runs `create index concurrently`.
- **SQLite** has one connection, which the migrator holds for the run.

If the future of a run is dropped part-way, the session is closed, so the lock is never left behind. Dropping a run does not undo the migrations that already finished.

## The migration table

The `Migrator` creates `kiseri_migration` on the first run, with this shape:

| Column | Type | Holds |
| --- | --- | --- |
| `name` | `varchar(255)`, primary key | The migration's name |
| `version` | `bigint` | Its version |
| `batch` | `integer` | The batch it ran in |
| `checksum` | `varchar(64)` | The SHA-256 of its file text |
| `executed_at` | `timestamp` | When it ran, from the database's `current_timestamp`, so every machine shares one clock |
| `execution_time_ms` | `integer` | How long it took |

`.table("name")` on the `Migrator` picks another table name, or `schema.table`. A name without a schema is created in, and read from, the connection's current schema on Postgres. `get_tables()` leaves a table named `kiseri_migration` out unless you ask for internal tables. A table you renamed with `.table(...)` is listed like any other unless you pass the same name as `DatabaseMetadataOptions::migration_table` to `get_tables_with`: [Schema builders](/guide/schema#read-the-schema) shows how.

## Where to go next

- [The kiseri command](/guide/cli) runs, rolls back, and inspects migrations from a terminal.
- [Schema builders](/guide/schema) are what a Rust migration calls.
- [Transactions](/guide/transactions) explains the pinned connection a run uses.
- [Errors](/guide/errors) lists the rest of `kiseri::Error`.
