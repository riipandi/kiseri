---
title: Database commands
description: "Create, drop, and reset a database with database:create, database:drop, and database:reset, and the confirmation that guards a remote server."
---

# Database commands

:::warning Unreleased
The database commands work in the repository on SQLite and Postgres. Nothing is released yet, and names and flags can change before v0.1.0. [The `kiseri` command](/guide/cli) says how to build the binary from a checkout.
:::

## database:create

`kiseri database:create` creates the database the URL names.

On Postgres it connects to the `postgres` database of the same server and runs `create database`, with the name quoted as an identifier. It fails with the server's message when the database exists. On SQLite it creates the file and any missing folders, and fails when the file exists:

```text
created database /home/harry/hogwarts/hogwarts.db
```

## database:drop

`kiseri database:drop [--force]` drops the database. On Postgres it checks `pg_database` through the `postgres` database, then runs `drop database if exists`, so a database that is already gone is not an error: it prints `nothing to drop: database <name> does not exist`. The server refuses while another session is connected to it. It refuses to drop `postgres` itself. On SQLite it deletes the file and its `-wal`, `-shm`, and `-journal` files, and prints `nothing to drop: <path> does not exist` when none exists. It checks the file first: one that does not start with the SQLite header (an empty file, which `database:create` writes, is fine) is an error and nothing is deleted, so a wrong path never removes someone else's file. It asks for [confirmation](#the-confirmation-on-destructive-commands) when the database is not local.

```text
dropped database /home/harry/hogwarts/hogwarts.db
```

`database:create` and `database:drop` both refuse `sqlite::memory:`, which lives only inside one running process.

## database:reset

`kiseri database:reset [--force]` is `database:drop`, `database:create`, and `migration:run` in one command, with the same confirmation as `database:drop`.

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
