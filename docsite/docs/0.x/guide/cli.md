---
title: The Kiseri command
description: Every Kiseri command and flag, the kiseri.toml keys, how the database URL and .env are found, the confirmation on destructive commands, Rust migrations, and embedding the commands in your own CLI.
---

# The `kiseri` command

:::warning Unreleased
The commands on this page work in the repository on SQLite and Postgres. Nothing is released yet: the `kiseri` binary that Homebrew and crates.io carry today (0.0.0) only prints its version, so [build it from a checkout](#install). Names and flags can change before v0.1.0.
:::

`kiseri` runs migrations, seeds, and one-off queries from a terminal, and creates or drops databases. It adds no migration logic of its own: every migration command drives the [`Migrator`](/guide/migrations), and the CLI supplies the flags, the configuration, the output, and a confirmation on destructive commands.

Commands are named `<group>:<verb>`, such as `migration:run` or `seed:create`.

## Install

Until v0.1.0, install the binary from a checkout of the repository. A `git` dependency does not work, because the repository uses Git's SHA-256 object format and Cargo can fetch only SHA-1 repositories (see [Installation](/guide/installation#try-the-library)).

```sh
git clone https://github.com/riipandi/kiseri
cargo install --path kiseri/crates/kiseri-cli
kiseri --version
```

```text
kiseri 0.0.0
```

The binary carries both drivers. To build one with a single driver, see [Cargo features](#cargo-features).

## A first run

This session creates a SQLite database with two tables, loads some rows, and reads them back. The paths that commands print are absolute; the examples show them under `/home/harry/hogwarts`.

```sh
mkdir hogwarts && cd hogwarts
kiseri init
```

```text
created /home/harry/hogwarts/kiseri.toml
created /home/harry/hogwarts/migrations
```

`kiseri init` writes a `kiseri.toml` with every key commented out, and an empty `migrations/` folder. Put the database in a `.env` file beside it, so the connection string stays out of version control:

```sh
echo 'DATABASE_URL=sqlite:hogwarts.db' > .env
kiseri migration:create create_house_table
kiseri migration:create create_wizard_table
```

```text
created /home/harry/hogwarts/migrations/000001_create_house_table.sql
created /home/harry/hogwarts/migrations/000002_create_wizard_table.sql
```

Each file is a template made from its name. Fill in both sections of each file:

```sql
-- +kiseri-up
create table house (
    id integer primary key,
    name text not null unique
);

-- +kiseri-down
drop table house;
```

```sql
-- +kiseri-up
create table wizard (
    id integer primary key,
    first_name text not null,
    last_name text not null,
    house_id integer references house (id)
);

-- +kiseri-down
drop table wizard;
```

Run them and check where each one stands:

```sh
kiseri migration:run
kiseri migration:status
```

```text
migrated  000001_create_house_table  (0 ms)
migrated  000002_create_wizard_table  (0 ms)
name                        state    batch  applied at
000001_create_house_table   applied  1      2026-12-14 06:16:37
000002_create_wizard_table  applied  1      2026-12-14 06:16:37
```

Add a seed, run it, and query the result:

```sh
kiseri seed:create sort_houses
```

Write the rows into `seeds/sort_houses.sql`. A seed has no markers, and it should be safe to run twice, because nothing records that it ran:

```sql
insert or ignore into house (id, name) values (1, 'Gryffindor'), (2, 'Ravenclaw');
insert or ignore into wizard (id, first_name, last_name, house_id) values
    (1, 'Harry', 'Potter', 1),
    (2, 'Hermione', 'Granger', 1),
    (3, 'Luna', 'Lovegood', 2);
```

```sh
kiseri seed:run
kiseri sql "select w.first_name, w.last_name, h.name as house from wizard w join house h on h.id = w.house_id order by w.id"
```

```text
seeded  sort_houses  (0 ms)
first_name  last_name  house
----------  ---------  ----------
Harry       Potter     Gryffindor
Hermione    Granger    Gryffindor
Luna        Lovegood   Ravenclaw
(3 rows)
```

## Global flags

Three flags work on every command, before or after its name.

| Flag | Meaning |
| --- | --- |
| `-c, --config <FILE>` | Use this config file instead of the nearest `kiseri.toml`. A relative path is relative to the working directory |
| `-C <DIR>` | Run as if started in this directory |
| `--database-url <URL>` | Connect to this database, ahead of every other source of the URL |

`kiseri --version` prints the version, and `kiseri help <command>` or `kiseri <command> --help` prints a command's flags.

## Commands

| Command | What it does |
| --- | --- |
| [`init`](#init) | Write `kiseri.toml` and an empty migrations folder |
| [`completions <shell>`](#completions) | Print a shell completion script |
| [`migration:create <name>`](#migrationcreate) | Write a new migration file |
| [`migration:run`](#migrationrun) | Apply every pending migration |
| [`migration:rollback`](#migrationrollback) | Roll back the last batch, the last N, or back to a named migration |
| [`migration:reset`](#migrationreset) | Roll back every migration |
| [`migration:fresh`](#migrationfresh) | Drop every table and view, then run every migration |
| [`migration:status`](#migrationstatus) | List every migration with its state |
| [`migration:fix`](#migrationfix) | Renumber timestamp migrations into the sequence |
| [`seed:create <name>`](#seedcreate) | Write a new seed file |
| [`seed:run`](#seedrun) | Run the seeds in name order |
| [`database:create`](#databasecreate) | Create the database the URL names |
| [`database:drop`](#databasedrop) | Drop it |
| [`database:reset`](#databasereset) | Drop it, create it again, and run every migration |
| [`sql <query>`](#sql) | Run one statement and print the result |

### init

Writes `kiseri.toml` into the working directory (or the `-C` directory) and creates `migrations/` if it is missing. Every key in the file is commented out and shows its default. `init` never overwrites: if `kiseri.toml` exists it fails and touches nothing. It reads no configuration, so a broken `kiseri.toml` higher up the tree cannot block it.

### completions

`kiseri completions <shell>` prints a completion script to stdout. The shell is `bash`, `elvish`, `fish`, `powershell`, or `zsh`. For zsh:

```sh
kiseri completions zsh > ~/.zfunc/_kiseri
```

### migration:create

`kiseri migration:create <name> [--timestamp] [--rust]` writes a new file in the migrations folder and creates the folder if it is missing. It never overwrites a file.

The name is snake case: `a-z`, `0-9`, and `_`, at most 200 characters. The name also picks the template:

| Name | Template |
| --- | --- |
| `create_<table>_table` | `create table <table>` in the up section, `drop table` in the down section |
| `add_<column>_to_<table>` or `<column>_to_<table>` | `alter table <table> add column <column>` in the up section, `drop column` in the down section. The last `_to_` splits the name, so a column may contain one |
| anything else | empty up and down sections |

The version is the next sequence number: one above the highest sequential version in the folder, as six digits (`000001`). A gap is not filled, and a timestamp version never counts. `--timestamp`, or `naming = "timestamp"` in `kiseri.toml`, writes a UTC `YYYYMMDDHHMMSS` version instead. `--rust` writes a `.rs` file with `up` and `down` functions in place of a `.sql` file; see [Rust migrations](#rust-migrations).

### migration:run

`kiseri migration:run [--seed] [--allow-unordered] [--ignore-checksum]` applies every pending migration in version order, as one batch. It prints one line per migration, and `nothing to migrate` when there is nothing to do.

```text
migrated  000001_create_house_table  (0 ms)
migrated  000002_create_wizard_table  (0 ms)
```

| Flag | Meaning |
| --- | --- |
| `--seed` | Run the [seeds](#seedrun) after the migrations. They are read first, so a seed that does not parse stops the command before any migration runs |
| `--allow-unordered` | Accept a pending migration that sorts before one already applied. `allow_unordered = true` in `kiseri.toml` does the same |
| `--ignore-checksum` | Do not compare the checksums of applied migrations |

Without `--allow-unordered`, a migration added behind an applied one is an error:

```text
error: migration error: migration `000002_create_wizard_table` is pending but `000003_create_spell_table`, a later version, already ran
```

An applied file that was edited is an error as well, and `migration:status` shows it as `changed`:

```text
error: migration error: migration `000001_create_house_table` was applied with checksum f6fd0bae7dbf28175cc026c0927e4d1e101d6a671f63a4ce6c6ce0a728d93f3b but its file is now bd1d58ab8265d3f41b46afd50d70c0d928303504ff8e126e477adf9cb3ecda0a
```

On Postgres, a second migrator that starts while another holds the migration lock waits for it, and gives up after an hour with `waited 3600s for the migration lock and gave up: another migrator holds it` (`MigrationError::LockTimeout`) before it touches the database. SQLite has one connection and takes no lock.

### migration:rollback

`kiseri migration:rollback [--step <N> | --to <NAME>] [--ignore-checksum]` undoes migrations newest first, running each down section.

| Form | What it rolls back |
| --- | --- |
| no flag | The last batch, whole |
| `--step 2` | The last two applied migrations |
| `--to 000001_create_house_table` | Everything newer than that migration, so it is the last one applied. A migration that is not applied (pending, or no such name) is an error, and nothing runs: `--to` never applies a migration |

`--step` and `--to` cannot be combined. A rollback that reaches a migration with no down section fails before it changes anything, so a batch is never half undone. It prints `rolled back  <name>  (<n> ms)` per migration, or `nothing to roll back`.

### migration:reset

`kiseri migration:reset [--force] [--ignore-checksum]` rolls back every applied migration. It asks for [confirmation](#the-confirmation-on-destructive-commands) when the database is not local.

### migration:fresh

`kiseri migration:fresh [--seed] [--force]` drops every table and view in the current schema, then runs every migration. The migration table goes too. It prints a `dropped  <name>` line for each object, then the lines of `migration:run`:

```text
dropped  house
dropped  kiseri_migration
dropped  wizard
migrated  000001_create_house_table  (0 ms)
migrated  000002_create_wizard_table  (0 ms)
seeded  sort_houses  (0 ms)
```

On Postgres each object drops with `cascade`; on SQLite the command turns `foreign_keys` off while it drops and restores it afterwards. The migration files and the seeds are read before anything is dropped, so a bad folder fails with the database intact. The command is guarded the same way as `migration:reset`. [Known limits](#known-limits) lists what it does not drop.

### migration:status

`kiseri migration:status` prints every migration in version order and changes nothing:

```text
name                        state    batch  applied at
000001_create_house_table   applied  1      2026-12-14 06:16:37
000002_create_wizard_table  pending  -      -
```

The state is `applied`, `pending`, `changed` (it ran, but its file changed since), or `missing` (it ran, but its file is gone). `applied at` is the database's own clock; on Postgres it also shows fractional seconds (`2026-12-14 06:16:37.123456`), so the sample above reads differently there. A folder with no migrations prints `no migrations`.

### migration:fix

`kiseri migration:fix` renames every timestamp-versioned file to the next free sequence numbers, in timestamp order, as goose's `fix` does. It touches only files. Use it after a branch merge left timestamp files among the numbered ones.

```text
renamed  20261214060640_create_wizard_table.sql  ->  000003_create_wizard_table.sql
```

A checksum covers the file text, not its name, so a renamed migration that already ran keeps matching. Its row in the migration table still holds the old name, though, and the next run would report it missing. The command warns about each such file on stderr; rename the row's `name` and `version` to match. It fails before renaming anything when a target name exists, and prints `nothing to fix` when no file has a timestamp version.

### seed:create

`kiseri seed:create <name>` writes `<name>.sql` in the seeds folder, creating the folder if needed. The name is snake case, as for a migration. A seed has no version prefix, because seeds run in name order. The file starts with two comment lines and is never overwritten.

### seed:run

`kiseri seed:run [--only <name>]` runs every `.sql` file of the seeds folder, sorted by file name.

A seed has no markers: the whole file is the script. Statements are split as in a migration's up section, so `-- +kiseri-statement-begin` and `-- +kiseri-statement-end` keep a function body in one statement. The `-- +kiseri-up`, `-- +kiseri-down`, and `-- +kiseri-no-transaction` markers are an error in a seed.

Each seed runs in its own transaction. The first failing statement rolls that seed back and stops the run; seeds before it stay applied.

```text
seeded  sort_houses  (0 ms)
```

On a failure, stderr gets `failed  <name>  (rolled back)` and then the `error:` line. Without any seed files the command prints `no seeds to run`.

Every seed is read and split before the first one runs, so a file that does not parse stops the command with nothing changed. `--only` takes the file name with or without `.sql`, and fails when no seed has that name. An `.rs` file in the folder is an error, even when `--only` names another seed: [seeds are SQL only](#known-limits). Nothing records that a seed ran, so write each one to be safe to run again.

### database:create

`kiseri database:create` creates the database the URL names.

On Postgres it connects to the `postgres` database of the same server and runs `create database`, with the name quoted as an identifier. It fails with the server's message when the database exists. On SQLite it creates the file and any missing folders, and fails when the file exists:

```text
created database /home/harry/hogwarts/hogwarts.db
```

### database:drop

`kiseri database:drop [--force]` drops the database. On Postgres it checks `pg_database` through the `postgres` database, then runs `drop database if exists`, so a database that is already gone is not an error: it prints `nothing to drop: database <name> does not exist`. The server refuses while another session is connected to it. It refuses to drop `postgres` itself. On SQLite it deletes the file and its `-wal`, `-shm`, and `-journal` files, and prints `nothing to drop: <path> does not exist` when none exists. It checks the file first: one that does not start with the SQLite header (an empty file, which `database:create` writes, is fine) is an error and nothing is deleted, so a wrong path never removes someone else's file. It asks for [confirmation](#the-confirmation-on-destructive-commands) when the database is not local.

```text
dropped database /home/harry/hogwarts/hogwarts.db
```

`database:create` and `database:drop` both refuse `sqlite::memory:`, which lives only inside one running process.

### database:reset

`kiseri database:reset [--force]` is `database:drop`, `database:create`, and `migration:run` in one command, with the same confirmation as `database:drop`.

### sql

`kiseri sql "<query>" [--json]` runs one statement and prints the result. The text is sent to the database as written, with no parameters, as `psql -c` does. It is not guarded: `sql` runs `drop table` as readily as `select`, against any database the URL names, so check the URL.

A result with rows prints as a text table: the column names, a rule of dashes, one line per row, and a row count. Each column is padded to its widest cell, and the last is not padded.

```text
rival  n  r    t    b
-----  -  ---  ---  ------
NULL   1  2.5  Ron  \xcafe
(1 row)
```

With `--json` the same statement prints one array with an object per row, keys in column order:

```json
[{"rival":null,"n":1,"r":2.5,"t":"Ron","b":"\\xcafe"}]
```

A repeated column name keeps both members, which a JSON object library would merge.

How a value prints:

| Value | Text | JSON |
| --- | --- | --- |
| `NULL` | `NULL` | `null` |
| Boolean | `true`, `false` | `true`, `false` |
| Integer, real | `1`, `2.5` (a real keeps its point: `1.0`) | a number. A NaN or infinite real is `null` |
| Text | As is, except that a line break, carriage return, and tab show as `\n`, `\r`, `\t`, so a row stays on one line, and any other control character or bidirectional override shows as `\u{1b}`, so a value cannot drive your terminal. Column names get the same treatment | A string |
| Blob | `\x` and lowercase hex, as Postgres prints a `bytea` | The same text as a string |
| Date, time, timestamp | ISO 8601. A `timestamptz` is RFC 3339 in UTC | A string |
| UUID | Hyphenated | A string |
| JSON, `jsonb` | Compact, keys sorted | A nested value, not a string |

Dates, UUIDs, and JSON come from Postgres columns. SQLite stores them as plain text or blobs and returns them that way. A Postgres column type `kiseri` has no value for fails with the driver's message; casting it in the query (`::text`) is the way around that.

A statement that returns no rows prints differently in the two modes. A statement the database counted (an `insert`, `update`, `delete`, or DDL) reports its count, and any other statement, such as a `select` that matched nothing, reports no rows. The JSON array stays on stdout so a script can always parse it, and the count goes to stderr:

| Statement | Text stdout | `--json` stdout | `--json` stderr |
| --- | --- | --- | --- |
| `select` with no match | `(0 rows)` | `[]` | empty |
| `update` that changed one row | `1 row affected` | `[]` | `1 row affected` |
| `create table` | `0 rows affected` | `[]` | `0 rows affected` |

A failed statement exits 1 with the database's own message:

```text
error: database error: near "selct": syntax error (code 1)
```

## Configuration

`kiseri.toml` is optional, and so is every key in it. The block below lists every key at its default. `kiseri init` writes the same lines with a `#` in front of each, so the file starts out doing nothing.

```toml title="kiseri.toml"
database_url = "${DATABASE_URL}"

[migrations]
dir = "migrations"
table = "kiseri_migration"
naming = "sequential"
allow_unordered = false
runner = "cargo run --bin migrate --"

[seeds]
dir = "seeds"
```

| Key | Default | Meaning |
| --- | --- | --- |
| `database_url` | none | The database to connect to. See [The database URL](#the-database-url) |
| `[migrations] dir` | `migrations` | The folder of migration files |
| `[migrations] table` | `kiseri_migration` | The table that records applied migrations. `schema.table` is allowed |
| `[migrations] naming` | `sequential` | How `migration:create` versions a file: `sequential` or `timestamp` |
| `[migrations] allow_unordered` | `false` | Accept a pending migration that sorts before an applied one, as `--allow-unordered` does |
| `[migrations] runner` | none | The command that runs [Rust migrations](#rust-migrations) |
| `[seeds] dir` | `seeds` | The folder of seed files |

An unknown key is an error, so a typo such as `databse_url` never silently falls back to a default. A parse error names the line and the kind of the problem (`line 2: unknown field`), and never prints the line or any value from it, which could be the connection URL.

### Finding the file

`kiseri` uses the nearest `kiseri.toml` at or above the working directory, as rustfmt does, and `-c <file>` names one instead. A Cargo workspace can hold several apps, each with its own `kiseri.toml`, and `-C <dir>` starts in one of them from the root. Every relative path in a config, and the `.env` file, is relative to the folder that holds the `kiseri.toml`, never to the working directory. Without a config file, the working directory stands in.

### `${VAR}`

Any string value may read the environment with `${NAME}`. `kiseri` looks in the process environment first, then in the `.env` beside the config. A variable that is set in neither is an error that names it. A `$` that is not followed by `{` stays as it is, since passwords contain it. There is no default-value syntax. `database_url` is expanded only when a command connects, so an unset variable there does not block `migration:create`.

```toml
database_url = "sqlite:${DB_FILE}"
```

### The `.env` file

`kiseri` reads one `.env`, the one beside the config, with its own small parser. The process environment wins over it. The rules:

- One `KEY=VALUE` per line. An `export` prefix is allowed.
- A `#` starts a comment only at the start of a line. In an unquoted value it stays part of the value, and the value runs to the end of the line.
- A single-quoted value is literal. A double-quoted value understands `\n`, `\"`, and `\\`.
- There is no interpolation and no multi-line value. The last assignment of a name wins.
- A malformed line is an error that names the line number and never shows the value.

## The database URL

A command that connects takes the URL from the first of these:

1. `--database-url <URL>`
2. `database_url` in `kiseri.toml`, after `${VAR}` expansion
3. `DATABASE_URL` in the process environment
4. `DATABASE_URL` in the `.env` beside the config

Without any of them, a command that needs the database fails and lists these four places.

The scheme picks the driver:

| URL | Database |
| --- | --- |
| `postgres://user:password@host:5432/dbname`, `postgresql://...` | Postgres |
| `sqlite:hogwarts.db`, `sqlite://hogwarts.db` | A SQLite file. A relative path is relative to the config directory |
| `sqlite:///var/lib/hogwarts.db` | A SQLite file at an absolute path |
| `sqlite::memory:` | An in-memory SQLite database |

Any other scheme is an error that lists the supported ones:

```text
error: unsupported database URL `mysql://harry:***@db.example.com/hogwarts`; supported: postgres://, postgresql://, sqlite:<path>, sqlite://<path>, sqlite::memory:
```

An error shows a URL with its password replaced by `***`.

## The confirmation on destructive commands

`migration:reset`, `migration:fresh`, `database:drop`, and `database:reset` stop and ask before they run against a remote Postgres server. A database counts as local, and needs no confirmation, when it is a SQLite file or `sqlite::memory:`, or a Postgres URL that can only reach this machine: every host (in the URL and in any `host=` parameter) is `localhost`, an address in `127.0.0.0/8`, `::1`, a Unix socket directory, or absent, and every `hostaddr=` is a loopback address. `kiseri` reads the URL the way the driver does, and a URL it cannot read the same way (an `@` after the credentials, a malformed host) counts as remote.

Against any other host, the command prints the host and the database and waits for you to type the database name. A name that does not match changes nothing:

```text
About to drop the database `hogwarts` on db.example.com.
Type the database name to continue: azkaban
error: the name did not match; nothing was changed
```

`--force` skips the question. Without a terminal on stdin, such as in a script or CI, the command cannot ask, so it fails before it connects unless you pass `--force`:

```text
error: refusing to drop the database on db.example.com without --force: the database is not local and there is no terminal to confirm on
```

The check reads the URL and never the password. `migration:rollback`, `migration:run`, `seed:run`, and `sql` are not guarded.

## Exit codes and errors

| Code | Meaning |
| --- | --- |
| 0 | The command succeeded |
| 1 | The command failed: a bad config, a database error, a migration error, a refused confirmation |
| 2 | A usage error, such as an unknown command or two flags that conflict. clap prints it |

Progress and results go to stdout. A failure goes to stderr as `error: <message>`, followed by one `caused by:` line for each cause the message does not already hold. A failing migration prints the lines of the migrations that finished before it. A command handed to a [runner](#rust-migrations) exits with the runner's code.

## Rust migrations

The `kiseri` binary cannot load Rust code, so it cannot run a Rust migration itself. Instead, your project builds its own binary that carries the migrations, and `kiseri` hands commands to it.

When the migrations folder holds a `.rs` file, the commands that run migrations (`migration:run`, `rollback`, `reset`, `fresh`, `status`, and `database:reset`) start `[migrations] runner` and exit with its exit code. `migration:create` and `migration:fix` only touch files and never delegate. Without a `runner` the command fails and names the key:

```text
error: /home/harry/hogwarts/migrations holds Rust migrations, which the `kiseri` binary cannot run; set `runner` under `[migrations]` in kiseri.toml to the command that runs your binary, such as `runner = "cargo run --bin migrate --"`
```

The runner is split into words the way a shell splits them, but no shell runs it: quotes group words, a backslash outside quotes takes the next character, and nothing is expanded except `${VAR}`, which is read inside each word after the split, so a value with spaces stays one word. An unclosed quote is an error when the config loads. Before it starts the runner, `kiseri` prints the command to stderr (`running cargo run --bin migrate -- -c /home/harry/hogwarts/kiseri.toml migration:run`), with the password of any database URL hidden. It starts in the config directory with your command line, minus `-c` and `-C`, and the config file it found as `-c <absolute path>`. A runner that starts `kiseri` again fails instead of looping.

The binary the runner starts calls `kiseri_cli::run` with the migrations. This `src/bin/migrate.rs` embeds a folder with `migrations!` (see [Migrations](/guide/migrations/rust#embed-a-folder-with-migrations)), which needs the `macros` feature of `kiseri` and the `build.rs` that page describes:

```rust
use std::process::ExitCode;

fn main() -> ExitCode {
    kiseri_cli::run(kiseri::migrations!("migrations"))
}
```

```toml
[migrations]
runner = "cargo run --quiet --bin migrate --"
```

With a `migrations` folder that holds `000001_create_house_table.sql` and `000002_sort_the_first_years.rs`, `kiseri` now reaches both:

```text
$ kiseri migration:run
migrated  000001_create_house_table  (0 ms)
migrated  000002_sort_the_first_years  (0 ms)
$ kiseri migration:rollback
rolled back  000002_sort_the_first_years  (0 ms)
rolled back  000001_create_house_table  (0 ms)
```

`run` takes the same command line as `kiseri` and prints the same output, so you can also call your binary directly: `cargo run --bin migrate -- migration:status`. It returns the exit code to hand back from `main`.

:::warning Trust the config
The runner is a command line read from `kiseri.toml`, and `kiseri` finds that file by walking up from the working directory, so it may sit in a parent folder. In a folder that holds Rust migrations, `migration:run`, `rollback`, `reset`, `fresh`, `status`, and `database:reset` execute it. Treat the `kiseri.toml` of a repository you cloned like a Makefile: read its `runner` before you run a migration command there.
:::

## Embedding the commands in your own CLI

`kiseri-cli` is a library as well as a binary. The command groups are clap types, so your own command line can take them beside its own commands. Add `kiseri-cli`, `clap` with the `derive` feature, and `tokio`:

```rust
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use kiseri_cli::{Command, Context, GlobalArgs, MigrationCommand, SeedCommand, execute};

#[derive(Parser)]
#[command(name = "hogwarts", about = "The Hogwarts registry")]
struct App {
    #[command(flatten)]
    global: GlobalArgs,

    #[command(subcommand)]
    command: AppCommand,
}

#[derive(Subcommand)]
enum AppCommand {
    #[command(flatten)]
    Migration(MigrationCommand),
    #[command(flatten)]
    Seed(SeedCommand),
    /// Count the wizards
    Roster,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let app = App::parse();
    let result = async {
        let context = Context::resolve(&app.global)?;
        match app.command {
            AppCommand::Migration(command) => execute(&Command::Migration(command), &context).await,
            AppCommand::Seed(command) => execute(&Command::Seed(command), &context).await,
            AppCommand::Roster => {
                let db = context.connect()?;
                let wizards = db.select_from("wizard").select_all().execute().await?;
                println!("{} wizards", wizards.len());
                Ok(())
            }
        }
    }
    .await;
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(error.exit_code())
        }
    }
}
```

`GlobalArgs` adds `-c`, `-C`, and `--database-url`. `Context::resolve` finds the config, the `.env`, and the URL exactly as `kiseri` does, and `context.connect()` opens the database for your own commands. `execute` runs a command with the same output and [confirmation](#the-confirmation-on-destructive-commands) as `kiseri`. `Command` also has `Database`, `Sql`, `Init`, and `Completions` variants if you want those too.

`execute` reads the `.sql` files of the migrations folder, and it fails on an `.rs` file. A project with Rust migrations uses [`kiseri_cli::run`](#rust-migrations) instead, which embeds them.

## Cargo features

`kiseri-cli` has two features, both on by default:

| Feature | Adds |
| --- | --- |
| `postgres` | The Postgres driver, and the `postgres://` and `postgresql://` URLs |
| `sqlite` | The SQLite driver, and the `sqlite:` URLs |

A build with one feature left out does not compile that driver, and a URL for it fails naming the feature:

```text
error: this URL needs the SQLite driver, which this build leaves out; enable the `sqlite` feature of kiseri-cli
```

To keep one driver in your own binary, depend on `kiseri-cli` with `default-features = false, features = ["sqlite"]`. The `kiseri` binary of a release has both.

## Known limits

- **No TLS to Postgres.** The CLI connects to Postgres in plain text. Traffic to a remote server, passwords included, is not encrypted, and a URL with `sslmode=require` fails with the driver's error. Use the CLI against a local server, through an SSH tunnel, or inside a private network.
- **`migration:fresh` leaves some objects behind.** It drops the tables and views of the current schema. Types, sequences, functions, other schemas, and a materialized view that depends on none of the dropped tables stay. Use `database:reset` when you need all of them gone.
- **`sqlite::memory:` with `--seed` uses a second database.** A seed runs on its own connection, and an in-memory database exists only inside one connection, so the seeds find no tables. Use a file for `--seed`.
- **Seeds are SQL only.** There is no Rust seed. A migration that fills a table in Rust works as a seed that runs once.
- **The runner is untested on Windows.** Handing Rust migrations to `[migrations] runner` has been run only on macOS and Linux.
- **Turso and libSQL are not supported.** Their driver crates have no API yet, so no URL scheme selects them.

## Where to go next

- [Migrations](/guide/migrations) covers the file format, the `Migrator`, batches, checksums, and the migration table that every command above works on.
- [Drivers](/guide/drivers) explains the SQLite and Postgres drivers the commands open.
- [Installation](/guide/installation) lists the install channels and the crates.
