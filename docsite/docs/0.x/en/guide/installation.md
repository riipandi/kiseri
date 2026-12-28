---
title: Installation
description: Install the Kiseri command, see which crates make up the library, and add Kiseri and a driver to a project from crates.io.
---

# Installation

Kiseri v0.10.0 is on crates.io. The `kiseri` command runs migrations, seeds, database commands, and one-off queries, and the library has the query builder, the SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, SQL Server, and ClickHouse compilers, and drivers that run queries on all of them. [Below](#add-the-library) is how to add it to a project.

## The CLI

Each channel installs the same binary.

```sh
brew install riipandi/tap/kiseri   # Homebrew (macOS, Linux)
cargo binstall kiseri-cli          # prebuilt binary through cargo-binstall
cargo install kiseri-cli           # build from source
```

Check the install:

```sh
kiseri --version
```

[The `kiseri` command](/guide/cli) lists every command, the `kiseri.toml` keys, and how the binary finds the database. The binary does not reach DuckDB, because the engine adds minutes to the build and tens of megabytes to the binary: build your own with `cargo install kiseri-cli --features duckdb` ([DuckDB](/guide/drivers/official/duckdb#cli)).

### Docker {#docker}

Each release also puts the command in an image on GitHub Container Registry, for `linux/amd64` and `linux/arm64`. Mount your project at `/work`, where the image runs:

```sh
docker run --rm -v "$PWD:/work" -e DATABASE_URL ghcr.io/riipandi/kiseri:0.5 migration:run
```

The tags are `X.Y.Z`, `X.Y`, and `latest`, the newest release, and none has a `v`. The image runs SQL migrations and seeds itself. Rust migrations and Rust seeds need your own binary and cargo, which the image does not carry: see [Seeds](/guide/cli/seeds#rust-seeds).

## The crates

The library is split by job. Every crate is on crates.io.

| Crate | What it is |
| --- | --- |
| `kiseri` | The query builders, the `Dialect` traits and the default compiler, rows, transactions, and the driver traits. It names no database. The schema builders, schema introspection, and the migrator. Plugins (`WithSchema`, `CamelCase`, `ParseJsonResults`, `DeduplicateJoins`) |
| `kiseri-sqlite` | The SQLite dialect and its driver, on `rusqlite` |
| `kiseri-postgres` | The PostgreSQL dialect and its driver, on `tokio-postgres`, with the async runtime of your choice |
| `kiseri-turso` | The Turso dialect and its driver, on the embedded `turso` engine. |
| `kiseri-libsql` | The libSQL dialect and its driver, on `libsql` over HTTP, for a remote `libsql-server` or Turso Cloud. Needs tokio |
| `kiseri-mysql` | The MySQL and MariaDB dialects and their driver, on `mysql_async`, for MySQL 8.4 and MariaDB 10.11 and newer. Needs tokio |
| `kiseri-duckdb` | The DuckDB dialect and its driver, on `duckdb` with a bundled DuckDB 2.0. Needs no async runtime. Builds DuckDB from C++ source, which takes minutes |
| `kiseri-mssql` | The SQL Server dialect and its driver, on `tiberius`, for SQL Server 2022 and 2025. Needs tokio and a C compiler, because its TLS builds `aws-lc-sys` |
| `kiseri-clickhouse` | The ClickHouse dialect and its driver, on the official `clickhouse` client over HTTP, for ClickHouse 26.3 and 26.8. Needs tokio |
| `kiseri-macros` | `#[derive(FromRow)]`, `#[derive(Table)]`, `migrations!`, and `seeds!`, re-exported by `kiseri` with the `macros` feature |
| `kiseri-cli` | The `kiseri` command: migrations, seeds, database commands, and one-off queries. Also a library, so your own CLI can take its commands. See [the `kiseri` command](/guide/cli) |

Their pages say what each driver needs: [Turso](/guide/drivers/official/turso), [libSQL](/guide/drivers/official/libsql), [MySQL](/guide/drivers/official/mysql), [MariaDB](/guide/drivers/official/mariadb), [DuckDB](/guide/drivers/official/duckdb), [SQL Server](/guide/drivers/official/mssql), and [ClickHouse](/guide/drivers/official/clickhouse).

## Add the library

Add `kiseri` and the driver for your database:

```sh
cargo add kiseri kiseri-sqlite
```

Or write the dependencies in `Cargo.toml` and pick the features you need:

```toml title="Cargo.toml"
[dependencies]
kiseri = { version = "0.9", features = ["macros", "json", "uuid", "jiff"] }
kiseri-sqlite = { version = "0.9", features = ["json", "uuid", "jiff"] }
```

For Postgres, swap the driver. It runs on tokio by default (`runtime-tokio`), so add tokio for your `main`. The SQLite driver runs on a thread of its own and needs no async runtime:

```toml title="Cargo.toml"
[dependencies]
kiseri = { version = "0.9", features = ["macros", "json", "uuid", "jiff"] }
kiseri-postgres = { version = "0.9", features = ["json", "uuid", "jiff"] }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

For Turso, add `kiseri-turso`; it needs no async runtime. For libSQL, add `kiseri-libsql` and tokio, because the `libsql` client panics without a tokio reactor:

```toml title="Cargo.toml"
[dependencies]
kiseri = "0.9"
kiseri-turso = "0.9"
```

```toml title="Cargo.toml"
[dependencies]
kiseri = "0.9"
kiseri-libsql = "0.9"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

For MySQL or MariaDB, add `kiseri-mysql` and tokio, because `mysql_async` panics on any other executor.:

```toml title="Cargo.toml"
[dependencies]
kiseri = "0.9"
kiseri-mysql = "0.9"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

For DuckDB, add `kiseri-duckdb`. It needs no async runtime, but it compiles DuckDB from source: about three minutes on a cold cache, and a binary of tens of megabytes. Use `default-features = false` when you only need its SQL:

```toml title="Cargo.toml"
[dependencies]
kiseri = "0.9"
kiseri-duckdb = "0.9"
```

For SQL Server, add `kiseri-mssql` and tokio, because `tiberius` runs on tokio. Its TLS compiles a C library (`aws-lc-sys`), so the build needs a C compiler:

```toml title="Cargo.toml"
[dependencies]
kiseri = "0.9"
kiseri-mssql = "0.9"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

For ClickHouse, add `kiseri-clickhouse` and tokio:

```toml title="Cargo.toml"
[dependencies]
kiseri = "0.9"
kiseri-clickhouse = "0.9"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

Kiseri needs Rust 1.90 or later. There is no backward compatibility before 1.0: a release that changes the API raises the minor number, and the old API is removed, not deprecated. `"0.9"` takes patch releases only, so read the [release notes](/releases) before you move to the next minor.

The pages describe the `main` branch, which can be ahead of the release you use. To try what is on `main`, clone the repository next to your project (`git clone https://github.com/riipandi/kiseri`, Git 2.29 or later) and depend on it by path, for example `kiseri = { path = "../kiseri/crates/kiseri" }`. A `git = "..."` dependency does not work: the repository uses Git's SHA-256 object format, and Cargo can fetch only SHA-1 repositories.

:::tip Database versions
Postgres needs a server 17 or newer, MySQL a server 8.4 or newer, MariaDB a server 10.11 or newer, SQL Server 2022 or newer, ClickHouse 26.3 or newer, and the SQLite and DuckDB drivers bundle SQLite 3.55.0 and DuckDB 2.0.1. See [Supported database versions](/guide/limitations#supported-database-versions) for each database.
:::

### Features

`kiseri-sqlite`, `kiseri-postgres`, `kiseri-mysql`, `kiseri-mssql`, `kiseri-duckdb`, and `kiseri-clickhouse` have one default feature, `driver`, which builds the driver and the library it wraps. Every other feature is off by default and adds a conversion, a derive, or logging:

| Crate | Feature | Adds |
| --- | --- | --- |
| `kiseri` | `json` | `Value::Json`, on `serde_json` |
| `kiseri` | `uuid` | `Value::Uuid`, on `uuid` |
| `kiseri` | `jiff` | `Value::Date`, `Value::Time`, `Value::DateTime`, and `Value::Timestamp`, on `jiff` |
| `kiseri` | `macros` | `#[derive(FromRow)]`, `#[derive(Table)]`, `migrations!`, which embeds a folder of [migrations](/guide/migrations/rust#embed-a-folder-with-migrations), and `seeds!`, which does the same for seeds. The derive's `#[kiseri(json)]` field attribute also needs `json` |
| `kiseri` | `tracing` | One `tracing` event per query that runs: see [Logging queries](/guide/operations/logging) |
| `kiseri-sqlite`, `kiseri-postgres`, `kiseri-mysql`, `kiseri-mssql`, `kiseri-duckdb`, `kiseri-clickhouse` | `driver` (default) | `SqliteDriver` and `rusqlite`, `PostgresDriver` with `tokio-postgres`, `deadpool`, and tokio's I/O traits, `MysqlDriver` with `mysql_async`, `deadpool`, and tokio, `MssqlDriver` with `tiberius`, `deadpool`, and tokio, `DuckdbDriver` with `duckdb` and a bundled DuckDB, or `ClickhouseDriver` with `clickhouse` and tokio. Turn it off with `default-features = false` to keep the dialect alone: see [Drivers](/guide/drivers#compile-only-use-without-the-driver) |
| `kiseri-postgres` | `runtime-tokio` (default) | `TokioRuntime` and `PostgresDriver::connect(url)`, which runs on tokio |
| `kiseri-postgres` | `runtime-smol` | `SmolRuntime`, on `async-io` and `async-net`. It can be on beside `runtime-tokio`; the builder picks one. Turn off the default features to run with no tokio runtime: see [Postgres driver](/guide/drivers/official/postgres) |
| `kiseri-postgres` | `tls` | `PostgresDriverBuilder::tls(connector)`, for a connector from `postgres-native-tls` or `tokio-postgres-rustls`: see [Postgres driver](/guide/drivers/official/postgres#tls) |
| `kiseri-postgres` | `neon` | TLS built in for hosts under `neon.tech`, and the pooler setting for Neon's pooled hosts. Turns on `tls`: see [Neon](/guide/drivers/official/neon) |
| `kiseri-mysql` | `tls` | Encrypted connections, TLS 1.2 and 1.3 on `rustls` and `ring`, asked for with `require_ssl=true` in the URL, for MySQL and MariaDB: see [MySQL driver](/guide/drivers/official/mysql#tls) |
| `kiseri-sqlite`, `kiseri-postgres`, `kiseri-mysql`, `kiseri-mssql`, `kiseri-duckdb`, `kiseri-clickhouse`, `kiseri-turso`, `kiseri-libsql` | `json`, `uuid`, `jiff` | Turn on the feature of the same name in `kiseri`, and make the driver bind and decode those values. Postgres maps them to its native types, MySQL binds JSON and UUIDs as text and decodes `json` and the date and time columns, SQL Server binds a UUID as `uniqueidentifier` and JSON as text and reads dates and times from its date types, DuckDB binds JSON and UUIDs as text and reads them back as text, ClickHouse uses its own types and reads arrays, maps, and tuples as JSON, and the others store them as text or blobs |
| `kiseri-turso` | `sync` | `TursoSync` and `TursoDriverBuilder::sync`, which keep a local file in step with a remote Turso database. Adds `tokio`, `hyper`, and `rustls`: see [Turso driver](/guide/drivers/official/turso#sync-with-turso-cloud) |

Turn on the same value features on `kiseri` and on the driver crate you use. Without one, its `Value` variant does not exist.

### Where to go next

- [Query builder](/guide/query-builder) shows how a query compiles, with the SQL it produces.
- [Running queries](/guide/running-queries) connects a driver and runs them.
- [Schema builders](/guide/schema) create tables and indexes, and [migrations](/guide/migrations) run those changes in order.
- [The `kiseri` command](/guide/cli) runs migrations and seeds from a terminal.
