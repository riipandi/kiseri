---
title: Configuration
description: Write kiseri.toml with init, every key and its default, how the config file, the .env file, and the database URL are found, and which URLs are supported.
---

# Configuration

## init

Writes `kiseri.toml` into the working directory (or the `--dir` directory) and creates `migrations/` if it is missing. Every key in the file is commented out and shows its default. `init` never overwrites: if `kiseri.toml` exists it fails and touches nothing. It reads no configuration, so a broken `kiseri.toml` higher up the tree cannot block it.

## Configuration

`kiseri.toml` is optional, and so is every key in it. The block below lists every key at its default. `kiseri init` writes the same lines with a `#` in front of each, so the file starts out doing nothing.

```toml title="kiseri.toml"
database_url = "${DATABASE_URL}"
transaction_pooler = false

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
| `transaction_pooler` | `false` | `database_url` goes through a Postgres pooler in transaction mode. See [Behind a transaction pooler](#transaction-pooler) |
| `[migrations] dir` | `migrations` | The folder of migration files. It must stay inside the project folder, and a symlink is refused |
| `[migrations] table` | `kiseri_migration` | The table that records applied migrations. `schema.table` is allowed |
| `[migrations] naming` | `sequential` | How `migration:create` versions a file: `sequential` or `timestamp` |
| `[migrations] allow_unordered` | `false` | Accept a pending migration that sorts before an applied one, as `--allow-unordered` does |
| `[migrations] runner` | none | The command that runs [Rust migrations](/guide/cli/migrations#rust-migrations) |
| `[seeds] dir` | `seeds` | The folder of seed files. It must stay inside the project folder, and a symlink is refused |
| `[schema] output` | `src/schema.rs` | The file [`schema:generate`](/guide/cli/schema) writes |

An unknown key is an error, so a typo such as `databse_url` never silently falls back to a default. A parse error names the line and the kind of the problem (`line 2: unknown field`), and never prints the line or any value from it, which could be the connection URL.

### Finding the file

`kiseri` uses the nearest `kiseri.toml` at or above the working directory, as rustfmt does, and `-c <file>` names one instead. A Cargo workspace can hold several apps, each with its own `kiseri.toml`, and `-D <dir>` (`--dir`) starts in one of them from the root. Every relative path in a config, and the `.env` file, is relative to the folder that holds the `kiseri.toml`, never to the working directory. Without a config file, the working directory stands in.

### `${VAR}`

Any string value may read the environment with `${NAME}`. `kiseri` looks in the process environment first, then in the `.env` beside the config; with `--env-file`, in that file first, then in the process environment. A variable that is set in neither is an error that names it. A `$` that is not followed by `{` stays as it is, since passwords contain it. There is no default-value syntax. `database_url` is expanded only when a command connects, so an unset variable there does not block `migration:create`.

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

### Naming an env file

`--env-file <FILE>` loads that file instead of the `.env` beside the config, and the flag wins: a variable in the file beats the same variable in the process environment, so one shell can run the same app against several databases (`kiseri --env-file staging.env migration:run`). The file uses the same format as `.env`. A relative path is relative to the working directory, after `-D`, as `-c` is. Unlike the default `.env`, which may be missing, a file you name must exist and be readable; otherwise the error names the path. A name the file lacks still comes from the process environment. `--database-url` and `database_url` in `kiseri.toml` still come first for the URL, `init` and `completions` ignore the flag, and a [Rust migration runner](/guide/cli/migrations#rust-migrations) gets the file by its absolute path.

## The database URL

A command that connects takes the URL from the first of these:

1. `--database-url <URL>`
2. `database_url` in `kiseri.toml`, after `${VAR}` expansion
3. `DATABASE_URL` in the process environment
4. `DATABASE_URL` in the `.env` beside the config

With `--env-file`, the file stands in for the `.env` and moves ahead of the process environment: 3 is the file, 4 is the process environment.

Without any of them, a command that needs the database fails and lists these four places.

The scheme picks the driver:

| URL | Database |
| --- | --- |
| `mysql://user:password@host:3306/dbname` | MySQL or MariaDB, whichever the server is: see [MySQL and MariaDB](#mysql-and-mariadb). Add `?require_ssl=true` to encrypt the link: see [MySQL over TLS](#mysql-over-tls) |
| `mariadb://user:password@host:3306/dbname` | The same as `mysql://`. The scheme changes nothing but the name you write |
| `mssql://user:password@host:1433/dbname` | SQL Server. Encrypted by default; add `?trust_server_certificate=true` for a server with a self-signed certificate: see [SQL Server over TLS](#sql-server-over-tls) |
| `postgres://user:password@host:5432/dbname`, `postgresql://...` | Postgres. Add `?sslmode=require` to encrypt the link: see [Postgres over TLS](#postgres-over-tls) |
| `clickhouse://user:password@host:8123/dbname` | ClickHouse over plain HTTP. The URL takes no parameters. The password is not encrypted, so the command warns when the host is not local |
| `clickhouses://user:password@host:8443/dbname` | ClickHouse over TLS. The certificate is checked against the bundled `webpki-roots` certificates, not your system's store |
| `sqlite:hogwarts.db`, `sqlite://hogwarts.db` | A SQLite file. A relative path is relative to the config directory |
| `sqlite:///var/lib/hogwarts.db` | A SQLite file at an absolute path |
| `sqlite::memory:` | An in-memory SQLite database |
| `turso:hogwarts.db`, `turso://hogwarts.db`, `turso:///var/lib/hogwarts.db` | An embedded Turso file, with the path rules of `sqlite:`. Needs the `turso` feature |
| `turso::memory:` | An in-memory Turso database |
| `duckdb:hogwarts.duckdb`, `duckdb://hogwarts.duckdb`, `duckdb:///var/lib/hogwarts.duckdb` | A DuckDB file, with the path rules of `sqlite:`. Needs the `duckdb` feature, which is off by default and which the release binary leaves out: see [DuckDB](/guide/drivers/official/duckdb#cli) |
| `duckdb::memory:` | An in-memory DuckDB database |
| `http://127.0.0.1:8080` | A libSQL server such as `sqld`. Needs the `libsql` feature. `libsql://` and `https://` URLs are refused for now, because the CLI carries no TLS connector |

Any other scheme is an error that lists the supported ones:

```text
error: unsupported database URL `redis://harry:***@db.example.com/hogwarts`; supported: clickhouse://, clickhouses://, mssql://, mysql://, mariadb://, postgres://, postgresql://, sqlite:<path>, sqlite://<path>, sqlite::memory:, turso:<path>, turso://<path>, turso::memory:, duckdb:<path>, duckdb://<path>, duckdb::memory:, http://, https://, libsql://
```

An error shows a URL with its password replaced by `***`, including a `password=` value after `?` or `#`. A MySQL or MariaDB URL parameter whose value is rejected names the parameter and leaves the value out.

### MySQL and MariaDB {#mysql-and-mariadb}

The scheme `mysql://` or `mariadb://` tells the driver how to read the URL, and nothing else. Every command asks the server what it is when it connects (`select version()`), and runs the dialect that matches: a `mysql://` URL to a MariaDB server runs MariaDB, and a `mariadb://` URL to a MySQL server runs MySQL. `schema:generate` depends on it, because the two catalogs differ. A wrong host or password fails at that first connection, before the command does any work, with the server's message and not the URL.

`database:create`, `database:drop`, and `database:reset` run `create database` and `drop database` on a maintenance connection, and work the same on both servers.

### MySQL over TLS {#mysql-over-tls}

The `kiseri` command is built with the `tls` feature of `kiseri-mysql`, so a `mysql://` or `mariadb://` URL can ask for TLS, and the URL parameters decide how strict the check is:

| URL parameter | What happens |
| --- | --- |
| `require_ssl=true` | The link is encrypted. The certificate chain is checked against the bundled `webpki-roots` certificates, not your system's store, and the host name must match |
| `require_ssl=true&sslrootcert=<path>` | The same, and the certificates in the PEM file are trusted too, next to the bundled ones |
| `require_ssl=true&verify_ca=false` | The link is encrypted, but any certificate is accepted, so nothing proves who answered |

A server with a certificate of its own, such as the one a fresh MySQL makes for itself, or one from a private authority, fails the first form with `invalid peer certificate: UnknownIssuer`. Name the root certificate of that authority with `sslrootcert`: the path of a PEM file, absolute or relative to the directory of `kiseri.toml`. The command reads the file once and takes the parameter out of the URL before the driver sees it. A file that cannot be read, is not PEM, or holds no certificate fails with an error that names the path and leaves the URL out. `sslrootcert` needs `require_ssl=true`, and it adds trust: the host name must still match the certificate. `verify_identity=false` does not skip that check yet, because `mysql_async` 0.37.1 misses the name error `rustls` 0.23 returns, so there is no MySQL form of `verify-ca`. On a network you control, `verify_ca=false` accepts any certificate. A build of `kiseri-cli` without the `mysql` feature fails on a `mysql://` URL and names the feature.

### SQL Server over TLS {#sql-server-over-tls}

A `mssql://` URL is encrypted unless it says `encrypt=false`, and the server's certificate must check out against your system's trusted roots. SQL Server makes a self-signed certificate for itself, so a local or test server needs `trust_server_certificate=true`, which accepts any certificate and proves nothing about who answered. The `kiseri` command takes the URL form only, with no certificate file and no ADO string. See [SQL Server](/guide/drivers/official/mssql#tls).

```sh
kiseri --database-url 'mssql://harry:Expecto-Patronum1@localhost:1433/hogwarts?trust_server_certificate=true' migration:status
```

### Postgres over TLS {#postgres-over-tls}

The `kiseri` command is built with TLS for Postgres, through `rustls` on `ring` with the certificates of `webpki-roots`, so no OpenSSL is needed. The `sslmode` of the URL decides:

| `sslmode` | What happens |
| --- | --- |
| `disable` | Plain text, no TLS |
| `prefer`, or no `sslmode` | TLS when the server offers it, plain text when it does not. The certificate is not checked |
| `require` | TLS, or an error when the server does not offer it. The certificate is not checked |
| `verify-ca` | TLS, with the certificate chain checked against the bundled `webpki-roots` certificates and the `sslrootcert` file, if any. The host name is not checked |
| `verify-full` | `verify-ca`, and the host name is checked against the certificate |
| `allow` or any other value | Refused, with a message that lists the five modes above and leaves the URL out |

These are the meanings libpq gives the modes. `prefer` and `require` encrypt the link and do not prove who answered, so a machine in the middle can still read and change the traffic. Use `verify-full` for a server you can reach by a name its certificate carries, and `verify-ca` when the chain is the proof you have, such as a server reached by IP address.

A server whose certificate a private authority signed needs `sslrootcert=<path>`, as in libpq: the path of a PEM file with the root certificate, absolute or relative to the directory of `kiseri.toml`. The command reads it once, trusts its certificates next to the bundled ones, and takes the parameter out of the URL before the driver sees it. A file that cannot be read, is not PEM, or holds no certificate fails with an error that names the path and leaves the URL out. With a mode that does not check the certificate (`disable`, `prefer`, `require`), `sslrootcert` is refused: the file would be read and the chain still unchecked.

```text
postgres://harry:horcrux@db.hogwarts.test/hogwarts?sslmode=verify-full&sslrootcert=certs/hogwarts-root.pem
```

A host under `neon.tech` is never reached in plain text: with `sslmode=disable` the command still uses TLS and checks the certificate as `verify-full` does. Neon's own connection strings say `sslmode=require`, which does not check it, so write `verify-full` for the check.

### Behind a transaction pooler {#transaction-pooler}

A pooler in transaction mode, such as PgBouncer with `pool_mode = transaction`, cannot hold the migration lock. The command recognizes a pooled [Neon](/guide/drivers/official/neon) host by its name. For any other pooler, say so in `kiseri.toml`:

```toml title="kiseri.toml"
database_url = "postgres://hermione:crookshanks@db.example.com:6432/hogwarts"
transaction_pooler = true
```

```sh
kiseri --database-url "postgres://hermione:crookshanks@db.example.com:5432/hogwarts" migration:run
```

`migration:run`, `migration:rollback`, `migration:reset`, `migration:fresh`, and `database:reset` then refuse the pooled URL before they connect. The key does not apply to `--database-url`, so the direct URL there migrates.

### The libSQL auth token

A libSQL URL takes its auth token from the `authToken` query parameter, such as `http://127.0.0.1:8080?authToken=...`, and otherwise from `TURSO_AUTH_TOKEN` in the environment or the `.env`. The URL may not carry a user, a password, or a fragment. Prefer the variable: a URL on the command line shows in the process list. The CLI prints the token as `***` wherever it prints a URL. The token from `TURSO_AUTH_TOKEN` goes only to a local host (`localhost`, a name under `.localhost`, or a loopback address) or over TLS; for any other `http://` host the CLI refuses to connect, since a variable set for one database must not leak to another. Write the token in the URL as `authToken=` to send it there anyway: it then travels in clear text, and the CLI warns about it on stderr. `sqlite:` and `turso:` URLs name a file, so an `authToken` in one is refused.
