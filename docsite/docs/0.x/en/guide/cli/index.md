---
title: The Kiseri command
description: Install the kiseri binary, a first session, the flags every command takes, the list of commands with the page for each, and what the command cannot do yet.
---

# The `kiseri` command

`kiseri` runs migrations, seeds, and one-off queries from a terminal, and creates or drops databases. It adds no migration logic of its own: every migration command drives the [`Migrator`](/guide/migrations), and the CLI supplies the flags, the configuration, the output, and a confirmation on destructive commands.

Commands are named `<group>:<verb>`, such as `migration:run` or `seed:create`.

The commands are split by what you are doing. Each page below covers one group, and the table under [Commands](#commands) links to every command.

| Page | Read it when |
| --- | --- |
| [Configuration](/guide/cli/configuration) | You set up `kiseri.toml`, the `.env` file, or the database URL, or run `init` |
| [Migration commands](/guide/cli/migrations) | You create, run, roll back, or inspect migrations, or run Rust migrations through your own binary |
| [Seeds](/guide/cli/seeds) | You write or run seed files |
| [Database commands](/guide/cli/database) | You create, drop, or reset a database, and want to know when `kiseri` asks for confirmation |
| [The `sql` command](/guide/cli/sql) | You run one statement and print the result |
| [Completions and exit codes](/guide/cli/completions) | You set up shell completion, or script against the exit codes |
| [Embedding and features](/guide/cli/embedding) | You take the commands into your own CLI, or build the binary with one driver |

## Install

Install the binary with Cargo, or with Homebrew or cargo-binstall: [Installation](/guide/installation) lists the channels.

```sh
cargo install kiseri-cli
kiseri --version
```

```text
kiseri 0.8.0
```

The binary of a release carries six drivers: SQL Server, MySQL and MariaDB (one driver), Postgres, SQLite, Turso, and libSQL over `http://`. DuckDB is a seventh, behind the `duckdb` feature that a release leaves out: build your own with `--features duckdb` ([DuckDB](/guide/drivers/official/duckdb#cli)). ClickHouse is an eighth, behind the `clickhouse` feature, which a release leaves out too. To build one with a single driver, see [Cargo features](/guide/cli/embedding#cargo-features).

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
created /home/harry/hogwarts/migrations/00000001_create_house_table.sql
created /home/harry/hogwarts/migrations/00000002_create_wizard_table.sql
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
migrated  00000001_create_house_table  (0 ms)
migrated  00000002_create_wizard_table  (0 ms)
name                          state    batch  applied at
00000001_create_house_table   applied  1      2026-12-14 06:16:37
00000002_create_wizard_table  applied  1      2026-12-14 06:16:37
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

Four flags work on every command, before or after its name.

| Flag | Meaning |
| --- | --- |
| `-c, --config <FILE>` | Use this config file instead of the nearest `kiseri.toml`. A relative path is relative to the working directory |
| `-D, --dir <DIR>` | Run as if started in this directory. A relative `-c` and `--env-file` are relative to it |
| `--env-file <FILE>` | Load this file instead of the `.env` beside the config. Its values win over the process environment. A missing file is an error. See [the `.env` file](/guide/cli/configuration#naming-an-env-file) |
| `--database-url <URL>` | Connect to this database, ahead of every other source of the URL |

`kiseri --version` prints the version, and `kiseri help <command>` or `kiseri <command> --help` prints a command's flags.

## Commands

| Command | What it does |
| --- | --- |
| [`init`](/guide/cli/configuration#init) | Write `kiseri.toml` and an empty migrations folder |
| [`completions <shell>`](/guide/cli/completions#completions) | Print a shell completion script |
| [`migration:create <name>`](/guide/cli/migrations#migrationcreate) | Write a new migration file |
| [`migration:run`](/guide/cli/migrations#migrationrun) | Apply every pending migration |
| [`migration:rollback`](/guide/cli/migrations#migrationrollback) | Roll back the last batch, the last N, or back to a named migration |
| [`migration:reset`](/guide/cli/migrations#migrationreset) | Roll back every migration |
| [`migration:fresh`](/guide/cli/migrations#migrationfresh) | Drop every table and view, then run every migration |
| [`migration:status`](/guide/cli/migrations#migrationstatus) | List every migration with its state |
| [`migration:fix`](/guide/cli/migrations#migrationfix) | Renumber timestamp migrations into the sequence |
| [`seed:create <name>`](/guide/cli/seeds#seedcreate) | Write a new seed file (`--rust` for a Rust one) |
| [`seed:run`](/guide/cli/seeds#seedrun) | Run the seeds in name order |
| [`database:create`](/guide/cli/database#databasecreate) | Create the database the URL names |
| [`database:drop`](/guide/cli/database#databasedrop) | Drop it |
| [`database:reset`](/guide/cli/database#databasereset) | Drop it, create it again, and run every migration |
| [`schema:generate`](/guide/cli/schema#schemagenerate) | Write a `Table` struct for every table and view of the database |
| [`sql <query>`](/guide/cli/sql) | Run one statement and print the result |

## Known limits

- **TLS trusts the bundled certificates, and a private authority only through `sslrootcert`.** `require_ssl=true` for MySQL and MariaDB, and `sslmode=verify-ca` or `verify-full` for Postgres, check a server's certificate against the `webpki-roots` list and not your system's store. For a server signed by a private authority, name its root certificate with `sslrootcert=<path>` in the URL. MySQL and MariaDB have no `verify-ca`: the host name must match the certificate. See [Configuration](/guide/cli/configuration#mysql-over-tls).
- **Postgres `prefer` and `require` do not check the certificate.** `prefer` is the default when the URL has no `sslmode`, and it falls back to plain text when the server does not offer TLS. Use `sslmode=verify-ca` or `verify-full` to check it. `allow` is refused. See [Postgres over TLS](/guide/cli/configuration#postgres-over-tls).
- **`migration:fresh` leaves some objects behind.** It drops the tables and views of the current schema. Types, sequences (except on DuckDB, which drops the sequences of the current schema), functions, other schemas, and a materialized view that depends on none of the dropped tables stay. Use `database:reset` when you need all of them gone.
- **`migration:run --seed` on `sqlite::memory:` uses a second database.** `migration:run` seeds on its own connection, and an in-memory database exists only inside one connection, so the seeds find no tables. Use a file, or `migration:fresh --seed`, which seeds on the connection it migrated on.
- **A Rust seed needs your own binary.** The `kiseri` binary runs SQL seeds itself and hands Rust seeds to `[migrations] runner`, as it does Rust migrations ([Seeds](/guide/cli/seeds#rust-seeds)).
- **The runner is untested on Windows.** Handing Rust migrations and seeds to `[migrations] runner` has been run only on macOS and Linux.
- **libSQL over TLS is not supported.** `libsql://` and `https://` URLs are refused, because the CLI carries no TLS connector yet. Use an `http://` URL, such as a local `sqld` or a proxy in front of the database.

## Where to go next

- [Migrations](/guide/migrations) covers the file format, the `Migrator`, batches, checksums, and the migration table that every command above works on.
- [Drivers](/guide/drivers) explains the drivers the commands open.
- [Installation](/guide/installation) lists the install channels and the crates.
