---
title: Database commands
description: "Create, drop, and reset a database with database:create, database:drop, and database:reset, and the confirmation that guards a remote server."
---

# Database commands

## database:create

`kiseri database:create` creates the database the URL names.

On Postgres it connects to the `postgres` database of the same server and runs `create database`, with the name quoted as an identifier. It fails with the server's message when the database exists. On MySQL it connects to the same server with no database in the URL, keeping the credentials, host, port, and query, and runs `create database`, with the name quoted as an identifier; it fails with the server's message when the database exists. On SQL Server it connects to the `master` database of the same server, so a login whose default database is the one you are creating still connects, and runs `create database`; it fails with the server's message when the database exists. On ClickHouse it connects to the `system` database of the same server and does the same. On SQLite it creates the file and any missing folders, and fails when the file exists. DuckDB works the same, except that the command opens the file through the driver, because an empty file is no DuckDB database:

```text
created database /home/harry/hogwarts/hogwarts.db
```

## database:drop

`kiseri database:drop [--force]` drops the database. On Postgres it checks `pg_database` through the `postgres` database, then runs `drop database if exists`, so a database that is already gone is not an error: it prints `nothing to drop: database <name> does not exist`. The server refuses while another session is connected to it. It refuses to drop `postgres` itself. On MySQL it checks `information_schema.schemata`, then runs `drop database if exists`, and refuses `mysql`, `information_schema`, `performance_schema`, and `sys`, whatever the case. On SQL Server it refuses `master`, `model`, `msdb`, and `tempdb`, prints `nothing to drop` for a name `sys.databases` does not list, then ends every other session with `alter database .. set single_user with rollback immediate` and runs `drop database if exists`. A drop that fails after that leaves the database in single-user mode, and the next `database:drop` clears it. On ClickHouse it refuses `default`, `system`, and `information_schema`, whatever the case, prints `nothing to drop` for a name `system.databases` does not list, then runs `drop database if exists .. sync`, which waits until the data is gone. On DuckDB it deletes the file and its `.wal`, after it reads the magic `DUCK` in the file header, and it leaves the `<file>.tmp` directory where DuckDB spills big sorts and joins: remove that by hand. On SQLite it deletes the file and its `-wal`, `-shm`, and `-journal` files, and prints `nothing to drop: <path> does not exist` when none exists. It checks the file first: one that does not start with the SQLite header (an empty file, which `database:create` writes, is fine) is an error and nothing is deleted, so a wrong path never removes someone else's file. It asks for [confirmation](#the-confirmation-on-destructive-commands) when the database is not local.

```text
dropped database /home/harry/hogwarts/hogwarts.db
```

`database:create` and `database:drop` both refuse `sqlite::memory:`, `turso::memory:`, and `duckdb::memory:`, which live only inside one running process. A Turso file works as a SQLite file does, and `database:drop` also removes its `-log` file. All three commands refuse a libSQL URL before they ask or connect, because a server makes and removes its databases itself: use `turso db create` and `turso db destroy` on Turso Cloud, or the namespace calls of the admin API on `sqld`.

## database:reset

`kiseri database:reset [--force]` is `database:drop`, `database:create`, and `migration:run` in one command, with the same confirmation as `database:drop`.

## The confirmation on destructive commands

`migration:reset`, `migration:fresh`, `database:drop`, and `database:reset` stop and ask before they run against a remote Postgres, MySQL, MariaDB, SQL Server, ClickHouse, or libSQL server. A database counts as local, and needs no confirmation, when it is a SQLite, Turso, or DuckDB file or an in-memory database, a libSQL URL whose host is `localhost`, a name under `.localhost` (such as `hogwarts.localhost`, the form `sqld` reads a namespace from), or a loopback address, or a Postgres URL that can only reach this machine: every host (in the URL and in any `host=` parameter) is `localhost`, an address in `127.0.0.0/8`, `::1`, a Unix socket directory, or absent, and every `hostaddr=` is a loopback address. A MySQL, MariaDB, SQL Server, or ClickHouse URL is local only when its host is `localhost` or a loopback address as written: `127.1`, a percent-encoded host, and a URL with no host count as remote. `kiseri` reads the URL the way the driver does, and a URL it cannot read the same way (an `@` after the credentials, a malformed host) counts as remote.

Against any other host, the command prints the host and the database and waits for you to type the database name (for a libSQL server, its host). A name that does not match changes nothing:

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
