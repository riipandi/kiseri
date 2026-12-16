---
title: Configuration
description: Write kiseri.toml with init, every key and its default, how the config file, the .env file, and the database URL are found, and which URLs are supported.
---

# Configuration

:::warning Unreleased
The commands on this page work in the repository on SQLite and Postgres. Nothing is released yet, and names and flags can change before v0.1.0. [The `kiseri` command](/guide/cli) says how to build the binary from a checkout.
:::

## init

Writes `kiseri.toml` into the working directory (or the `-C` directory) and creates `migrations/` if it is missing. Every key in the file is commented out and shows its default. `init` never overwrites: if `kiseri.toml` exists it fails and touches nothing. It reads no configuration, so a broken `kiseri.toml` higher up the tree cannot block it.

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

[schema]
output = "src/schema.rs"
```

| Key | Default | Meaning |
| --- | --- | --- |
| `database_url` | none | The database to connect to. See [The database URL](#the-database-url) |
| `[migrations] dir` | `migrations` | The folder of migration files |
| `[migrations] table` | `kiseri_migration` | The table that records applied migrations. `schema.table` is allowed |
| `[migrations] naming` | `sequential` | How `migration:create` versions a file: `sequential` or `timestamp` |
| `[migrations] allow_unordered` | `false` | Accept a pending migration that sorts before an applied one, as `--allow-unordered` does |
| `[migrations] runner` | none | The command that runs [Rust migrations](/guide/cli/migrations#rust-migrations) |
| `[seeds] dir` | `seeds` | The folder of seed files |
| `[schema] output` | `src/schema.rs` | The file [`schema:generate`](/guide/cli/schema) writes |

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
