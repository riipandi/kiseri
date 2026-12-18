---
title: Installation
description: Install the Kiseri command, see which crates make up the library, and add Kiseri and a driver to a project from crates.io.
---

# Installation

Kiseri v0.1.0 is on crates.io. The `kiseri` command runs migrations, seeds, database commands, and one-off queries, and the library has the query builder, the SQLite and Postgres compilers, and drivers that run queries on both. [Below](#add-the-library) is how to add it to a project.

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

[The `kiseri` command](/guide/cli) lists every command, the `kiseri.toml` keys, and how the binary finds the database.

## The crates

The library is split by job, and each crate is on crates.io.

| Crate | What it is |
| --- | --- |
| `kiseri` | The query builders, the `Dialect` traits and the default compiler, rows, transactions, and the driver traits. It names no database. The schema builders, schema introspection, and the migrator. Plugins (`WithSchema`, `CamelCase`, `ParseJsonResults`, `DeduplicateJoins`) |
| `kiseri-sqlite` | The SQLite dialect and its driver, on `rusqlite` |
| `kiseri-postgres` | The PostgreSQL dialect and its driver, on `tokio-postgres`, with the async runtime of your choice |
| `kiseri-macros` | `#[derive(FromRow)]`, `#[derive(Table)]`, `migrations!`, and `seeds!`, re-exported by `kiseri` with the `macros` feature |
| `kiseri-cli` | The `kiseri` command: migrations, seeds, database commands, and one-off queries. Also a library, so your own CLI can take its commands. See [the `kiseri` command](/guide/cli) |

`kiseri-turso` and `kiseri-libsql` are in the repository, and only `kiseri-turso` has an API so far. Their names are reserved on crates.io at 0.0.0 and get no 0.1.0; the drivers ship in v0.2.0 (see the [roadmap](/guide/roadmap#database-support)).

## Add the library

Add `kiseri` and the driver for your database:

```sh
cargo add kiseri kiseri-sqlite
```

Or write the dependencies in `Cargo.toml` and pick the features you need:

```toml title="Cargo.toml"
[dependencies]
kiseri = { version = "0.1", features = ["macros", "json", "uuid", "jiff"] }
kiseri-sqlite = { version = "0.1", features = ["json", "uuid", "jiff"] }
```

For Postgres, swap the driver. It runs on tokio by default (`runtime-tokio`), so add tokio for your `main`. The SQLite driver runs on a thread of its own and needs no async runtime:

```toml title="Cargo.toml"
[dependencies]
kiseri = { version = "0.1", features = ["macros", "json", "uuid", "jiff"] }
kiseri-postgres = { version = "0.1", features = ["json", "uuid", "jiff"] }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

Kiseri needs Rust 1.89 or later. Below 1.0, a release that changes the API raises the minor number, so `"0.1"` takes patch releases only: read the [release notes](/releases) before you move to the next minor.

The pages describe the `main` branch, which can be ahead of the release you use. To try what is on `main`, clone the repository next to your project (`git clone https://github.com/riipandi/kiseri`, Git 2.29 or later) and depend on it by path, for example `kiseri = { path = "../kiseri/crates/kiseri" }`. A `git = "..."` dependency does not work: the repository uses Git's SHA-256 object format, and Cargo can fetch only SHA-1 repositories.

:::tip Database versions
Postgres needs a server 17 or newer, and the SQLite driver bundles SQLite 3.55.0. See [Supported database versions](/guide/limitations#supported-database-versions) for each database.
:::

### Features

Each driver crate has one default feature, `driver`, which builds the driver and the library it wraps. Every other feature is off by default and adds a conversion, a derive, or logging:

| Crate | Feature | Adds |
| --- | --- | --- |
| `kiseri` | `json` | `Value::Json`, on `serde_json` |
| `kiseri` | `uuid` | `Value::Uuid`, on `uuid` |
| `kiseri` | `jiff` | `Value::Date`, `Value::Time`, `Value::DateTime`, and `Value::Timestamp`, on `jiff` |
| `kiseri` | `macros` | `#[derive(FromRow)]`, `#[derive(Table)]`, `migrations!`, which embeds a folder of [migrations](/guide/migrations/rust#embed-a-folder-with-migrations), and `seeds!`, which does the same for seeds. The derive's `#[kiseri(json)]` field attribute also needs `json` |
| `kiseri` | `tracing` | One `tracing` event per query that runs: see [Logging queries](/guide/operations/logging) |
| `kiseri-sqlite`, `kiseri-postgres` | `driver` (default) | `SqliteDriver` and `rusqlite`, or `PostgresDriver` with `tokio-postgres`, `deadpool`, and tokio's I/O traits. Turn it off with `default-features = false` to keep the dialect alone: see [Drivers](/guide/drivers#compile-only-use-without-the-driver) |
| `kiseri-postgres` | `runtime-tokio` (default) | `TokioRuntime` and `PostgresDriver::connect(url)`, which runs on tokio |
| `kiseri-postgres` | `runtime-smol` | `SmolRuntime`, on `async-io` and `async-net`. It can be on beside `runtime-tokio`; the builder picks one. Turn off the default features to run with no tokio runtime: see [Postgres driver](/guide/drivers/official/postgres) |
| `kiseri-postgres` | `tls` | `PostgresDriverBuilder::tls(connector)`, for a connector from `postgres-native-tls` or `tokio-postgres-rustls`: see [Postgres driver](/guide/drivers/official/postgres#tls) |
| `kiseri-sqlite`, `kiseri-postgres` | `json`, `uuid`, `jiff` | Turn on the feature of the same name in `kiseri`, and make the driver bind and decode those values. Postgres maps them to its native types, and SQLite stores them as text or blobs |

Turn on the same value features on `kiseri` and on the driver crate you use. Without one, its `Value` variant does not exist.

### Where to go next

- [Query builder](/guide/query-builder) shows how a query compiles, with the SQL it produces.
- [Running queries](/guide/running-queries) connects a driver and runs them.
- [Schema builders](/guide/schema) create tables and indexes, and [migrations](/guide/migrations) run those changes in order.
- [The `kiseri` command](/guide/cli) runs migrations and seeds from a terminal.
