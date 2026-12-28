---
title: Running migrations
description: "Run migrations with the kiseri command or the Migrator: batches, rollback, status, hooks, checks before a run, errors, the lock, and the migration table."
---

# Running migrations

Migrations run from a terminal with the [`kiseri` command](/guide/cli), or from your code with the `Migrator`. The command drives the `Migrator`, so a migration behaves the same either way, and the checks, errors, lock, and table described below apply to both. To write the files first, see [SQL migrations](/guide/migrations/sql) and [Rust migrations](/guide/migrations/rust).

## From the command line

Each command maps to one method of the `Migrator`, and each prints one line per migration that ran. Follow a command's link for its flags, its output, and the configuration it reads; the [CLI guide](/guide/cli) holds all of that.

| Command | Method |
| --- | --- |
| [`kiseri migration:run`](/guide/cli/migrations#migrationrun) | `migrate_to_latest()` |
| [`kiseri migration:rollback`](/guide/cli/migrations#migrationrollback) | `rollback_batch()`. `--step N` is `migrate_down(n)` and `--to <name>` is `migrate_to(name)` |
| [`kiseri migration:reset`](/guide/cli/migrations#migrationreset) | `reset()` |
| [`kiseri migration:fresh`](/guide/cli/migrations#migrationfresh) | Drops every table and view, then runs `migrate_to_latest()` |
| [`kiseri migration:status`](/guide/cli/migrations#migrationstatus) | `status()`, printed as a table |

The command also writes migration files ([`migration:create`](/guide/cli/migrations#migrationcreate), which picks a create-table or alter-table template from the name) and reads the folder with `read_sql_dir`. A folder that holds Rust migrations goes to a binary of yours that calls `kiseri_cli::run`: see [Rust migrations in the CLI guide](/guide/cli/migrations#rust-migrations).

## From your code

The `Migrator` takes the database and a list of migrations, and runs them. Get the list in one of three ways: read a folder at run time or build it by hand (both below), or embed the folder in the binary with [`migrations!`](/guide/migrations/rust#embed-a-folder-with-migrations).

### Read SQL files at run time

`read_sql_dir` reads the `.sql` files of a folder when the program runs. It suits a tool that is not rebuilt for each migration. It ignores other files, such as a README, and returns an error for an `.rs` file, since a compiled program cannot load Rust code at run time. A symlink folder or file is an error. Use `migrations!` for a folder that holds Rust migrations.

```rust
use kiseri::migration::read_sql_dir;

let migrations = read_sql_dir("migrations")?;
```

### Build one by hand

`Migration::sql(file_name, text)` and `Migration::rust(file_name, source, up)` make a migration from text and functions you already hold, which is how a test builds one. Like the query builders, they never fail: a bad file name or a bad SQL file is kept, and the `Migrator` returns it before it runs anything.

### Run the migrations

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

For Postgres, build `db` from `PostgresDriver` and `PostgresDialect` as in [Postgres driver](/guide/drivers/official/postgres); the migrations and the `Migrator` stay the same.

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
00000001_create_house_table Pending
00000002_create_wizard_table Pending
00000003_sort_the_first_years Pending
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
00000001_create_house_table failed after 0 migrations: database error: no such table: spell_book (code 1)
```

When a migration's file changes after it ran, the message shows both checksums:

```text
migration error: migration `00000001_create_house_table` was applied with checksum 5a715d3b... but its file is now 83e64dcb...
```

## Two runs at once

Two copies of an application that migrate on start, such as a rolling deploy, must not apply the same migration twice. Every operation holds one connection for its whole run and takes a lock on it first.

- **Postgres** takes an advisory lock. A second migrator polls for it, waiting 100 ms between tries, and gives up after an hour with `MigrationError::LockTimeout`, which says how long it waited. When the first one ends, the second finds nothing left to do. Polling, rather than one blocking call, keeps a waiting migrator from deadlocking the other one when it runs `create index concurrently`. A pooler in transaction mode cannot hold the lock, so a run through one fails with `MigrationError::NoSession`: see [Behind a transaction pooler](/guide/drivers/official/postgres#transaction-pooler).
- **MySQL** polls `get_lock(name, 0)` every 100 ms and reads the answer, so a waiting migrator never blocks inside the server. The name is `kiseri_migration_` and the database's name, cut to 64 characters, the longest name MySQL takes. It gives up after an hour with `MigrationError::LockTimeout`. The lock belongs to the session and goes with it.
- **SQLite** has one connection, which the migrator holds for the run.
- **libSQL** keeps a lease of 60 seconds in a table of the database, which the migrator renews at the start of every migration. A run whose lease another run took over stops with `MigrationError::LockLost`. See [libSQL](/guide/drivers/official/libsql#migrations).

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

`.table("name")` on the `Migrator` picks another table name, or `schema.table`. A name without a schema is created in, and read from, the connection's current schema on Postgres. `get_tables()` leaves a table named `kiseri_migration` out unless you ask for internal tables. A table you renamed with `.table(...)` is listed like any other unless you pass the same name as `DatabaseMetadataOptions::migration_table` to `get_tables_with`: [Schema builders](/guide/schema/introspection) shows how.

## Where to go next

- [The `kiseri` command](/guide/cli) runs, rolls back, and inspects migrations from a terminal.
- [Schema builders](/guide/schema) are what a Rust migration calls.
- [Transactions](/guide/transactions) explains the pinned connection a run uses.
- [Errors](/guide/operations/errors) lists the rest of `kiseri::Error`.
