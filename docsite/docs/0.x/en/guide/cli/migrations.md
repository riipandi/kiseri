---
title: Migration commands
description: Create, run, roll back, reset, freshen, check, and renumber migrations from the terminal, and run Rust migrations through your own binary.
---

# Migration commands

Every migration command drives the [`Migrator`](/guide/migrations). The file format, batches, and checksums are on the [migrations pages](/guide/migrations).

## migration:create

`kiseri migration:create <name> [--timestamp] [--rust]` writes a new file in the migrations folder and creates the folder if it is missing. It never overwrites a file.

The name is snake case: `a-z`, `0-9`, and `_`, at most 200 characters. The name also picks the template:

| Name | Template |
| --- | --- |
| `create_<table>_table` | `create table <table>` in the up section, `drop table` in the down section |
| `add_<column>_to_<table>` or `<column>_to_<table>` | `alter table <table> add column <column>` in the up section, `drop column` in the down section. The last `_to_` splits the name, so a column may contain one |
| anything else | empty up and down sections |

The version is the next sequence number: one above the highest sequential version in the folder, as eight digits (`00000001`). A gap is not filled. `--timestamp`, or `naming = "timestamp"` in `kiseri.toml`, writes a UTC `YYYYMMDDHHMMSS` version instead. A folder uses one form: the command fails when the folder holds the other kind, and tells you to run [`migration:fix`](#migrationfix) or to pass `--timestamp`. `--rust` writes a `.rs` file with `up` and `down` functions in place of a `.sql` file; see [Rust migrations](#rust-migrations).

## migration:run

`kiseri migration:run [--seed] [--allow-unordered] [--ignore-checksum]` applies every pending migration in version order, as one batch. It prints one line per migration, and `nothing to migrate` when there is nothing to do.

```text
migrated  00000001_create_house_table  (0 ms)
migrated  00000002_create_wizard_table  (0 ms)
```

| Flag | Meaning |
| --- | --- |
| `--seed` | Run the [seeds](/guide/cli/seeds#seedrun) after the migrations. They are read first, so a seed that does not parse stops the command before any migration runs |
| `--allow-unordered` | Accept a pending migration that sorts before one already applied. `allow_unordered = true` in `kiseri.toml` does the same |
| `--ignore-checksum` | Do not compare the checksums of applied migrations |

Without `--allow-unordered`, a migration added behind an applied one is an error:

```text
error: migration error: migration `00000002_create_wizard_table` is pending but `00000003_create_spell_table`, a later version, already ran
```

An applied file that was edited is an error as well, and `migration:status` shows it as `changed`:

```text
error: migration error: migration `00000001_create_house_table` was applied with checksum f6fd0bae7dbf28175cc026c0927e4d1e101d6a671f63a4ce6c6ce0a728d93f3b but its file is now bd1d58ab8265d3f41b46afd50d70c0d928303504ff8e126e477adf9cb3ecda0a
```

On Postgres, a second migrator that starts while another holds the migration lock waits for it, and gives up after an hour with `waited 3600s for the migration lock and gave up: another migrator holds it` (`MigrationError::LockTimeout`) before it touches the database. On MySQL the lock is `get_lock`, polled the same way, and a migration is not atomic: see [Databases that cannot roll back DDL](/guide/migrations#databases-that-cannot-roll-back-ddl). SQLite has one connection and takes no lock.

A Postgres pooler in transaction mode cannot hold the lock, so the commands that migrate refuse one before they connect or drop anything. Pass the direct URL in `--database-url`: see [Behind a transaction pooler](/guide/cli/configuration#transaction-pooler).

## migration:rollback

`kiseri migration:rollback [--step <N> | --to <NAME>] [--force] [--ignore-checksum]` undoes migrations newest first, running each down section. It asks for [confirmation](/guide/cli/database#the-confirmation-on-destructive-commands) when the database is not local.

| Form | What it rolls back |
| --- | --- |
| no flag | The last batch, whole |
| `--step 2` | The last two applied migrations |
| `--to 00000001_create_house_table` | Everything newer than that migration, so it is the last one applied. A migration that is not applied (pending, or no such name) is an error, and nothing runs: `--to` never applies a migration |

`--step` and `--to` cannot be combined. A rollback that reaches a migration with no down section fails before it changes anything, so a batch is never half undone. It prints `rolled back  <name>  (<n> ms)` per migration, or `nothing to roll back`.

## migration:reset

`kiseri migration:reset [--force] [--ignore-checksum]` rolls back every applied migration. It asks for [confirmation](/guide/cli/database#the-confirmation-on-destructive-commands) when the database is not local.

## migration:fresh

`kiseri migration:fresh [--seed] [--force]` drops every table and view in the current schema, then runs every migration. The migration table goes too. It prints a `dropped  <name>` line for each object, then the lines of `migration:run`:

```text
dropped  house
dropped  kiseri_migration
dropped  wizard
migrated  00000001_create_house_table  (0 ms)
migrated  00000002_create_wizard_table  (0 ms)
seeded  sort_houses  (0 ms)
```

On Postgres each object drops with `cascade`; on MySQL, which has no `cascade`, it drops the views in one statement and the tables in another, so the server orders them by their foreign keys, and a failure part-way leaves some dropped, because DDL commits at once; on SQLite the command turns `foreign_keys` off while it drops and restores it afterwards; on SQL Server, which has no `cascade`, it first drops the foreign keys of every table, then the views and the tables one by one, and each drop is a statement of its own; on ClickHouse it drops the dictionaries, then the views, then the tables, one by one; on DuckDB, which drops one object per statement and refuses a table that another table's foreign key names, it drops the views, then the tables in passes, then the sequences of the current schema, so a key's sequence is gone before the next `migration:run`. The migration files and the seeds are read before anything is dropped, so a bad folder fails with the database intact. The command is guarded the same way as `migration:reset`. [Known limits](/guide/cli#known-limits) lists what it does not drop.

## migration:status

`kiseri migration:status` prints every migration in version order and changes nothing:

```text
name                          state    batch  applied at
00000001_create_house_table   applied  1      2026-12-14 06:16:37
00000002_create_wizard_table  pending  -      -
```

The state is `applied`, `pending`, `changed` (it ran, but its file changed since), or `missing` (it ran, but its file is gone). `applied at` is the database's own clock; on Postgres it also shows fractional seconds (`2026-12-14 06:16:37.123456`), so the sample above reads differently there. A folder with no migrations prints `no migrations`.

## migration:fix

`kiseri migration:fix` renames every timestamp-versioned file to the next free sequence numbers, in timestamp order, as goose's `fix` does. It touches only files. Use it after a branch merge left timestamp files among the numbered ones: the commands that run migrations refuse a folder that holds both, and `migration:fix` is the way out.

```text
renamed  20261214060640_create_wizard_table.sql  ->  00000003_create_wizard_table.sql
```

A checksum covers the file text, not its name, so a renamed migration that already ran keeps matching. Its row in the migration table still holds the old name, though, and the next run would report it missing. The command warns about each such file on stderr; rename the row's `name` and `version` to match. It fails before renaming anything when a target name exists, and prints `nothing to fix` when no file has a timestamp version.

## Rust migrations

The `kiseri` binary cannot load Rust code, so it cannot run a Rust migration itself. Instead, your project builds its own binary that carries the migrations, and `kiseri` hands commands to it.

When the migrations folder holds a `.rs` file, the commands that run migrations (`migration:run`, `rollback`, `reset`, `fresh`, `status`, and `database:reset`) start `[migrations] runner` and exit with its exit code. `migration:create` and `migration:fix` only touch files and never delegate. Without a `runner` the command fails and names the key:

```text
error: /home/harry/hogwarts/migrations holds Rust migrations, which the `kiseri` binary cannot run; set `runner` under `[migrations]` in kiseri.toml to the command that runs your binary, such as `runner = "cargo run --bin migrate --"`
```

The runner is split into words the way a shell splits them, but no shell runs it: quotes group words, a backslash outside quotes takes the next character, and nothing is expanded except `${VAR}`, which is read inside each word after the split, so a value with spaces stays one word. An unclosed quote is an error when the config loads. Before it starts the runner, `kiseri` prints the command to stderr (`running cargo run --bin migrate -- -c /home/harry/hogwarts/kiseri.toml migration:run`), with the password of any database URL hidden. It starts in the config directory with your command line, minus `-c`, `-D`, and `--env-file`, and the config file it found as `-c <absolute path>` (and the env file, when you named one, as `--env-file <absolute path>`). A runner that starts `kiseri` again fails instead of looping.

The binary the runner starts calls `kiseri_cli::run` with the migrations and the seeds (an empty `Vec` when it has none; [Rust seeds](/guide/cli/seeds#rust-seeds) reach it the same way). This `src/bin/migrate.rs` embeds a folder with `migrations!` (see [Migrations](/guide/migrations/rust#embed-a-folder-with-migrations)), which needs the `macros` feature of `kiseri` and the `build.rs` that page describes:

```rust
use std::process::ExitCode;

fn main() -> ExitCode {
    kiseri_cli::run(kiseri::migrations!("migrations"), Vec::new())
}
```

```toml
[migrations]
runner = "cargo run --quiet --bin migrate --"
```

With a `migrations` folder that holds `00000001_create_house_table.sql` and `00000002_sort_the_first_years.rs`, `kiseri` now reaches both:

```text
$ kiseri migration:run
migrated  00000001_create_house_table  (0 ms)
migrated  00000002_sort_the_first_years  (0 ms)
$ kiseri migration:rollback
rolled back  00000002_sort_the_first_years  (0 ms)
rolled back  00000001_create_house_table  (0 ms)
```

`run` takes the same command line as `kiseri` and prints the same output, so you can also call your binary directly: `cargo run --bin migrate -- migration:status`. It returns the exit code to hand back from `main`.

:::warning Trust the config
The runner is a command line read from `kiseri.toml`, and `kiseri` finds that file by walking up from the working directory, so it may sit in a parent folder. In a folder that holds Rust migrations, `migration:run`, `rollback`, `reset`, `fresh`, `status`, and `database:reset` execute it. Treat the `kiseri.toml` of a repository you cloned like a Makefile: read its `runner` before you run a migration command there.
:::
