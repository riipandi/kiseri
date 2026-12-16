---
title: Installation
description: Install the Kiseri command, see which crates make up the library, and add Kiseri and a driver to a project from a local checkout.
---

# Installation

Kiseri is unreleased. The published crates (0.0.0) have no API, and the published binary only prints its version. In the repository, the `kiseri` command runs migrations, seeds, database commands, and one-off queries, and the library has the query builder, the SQLite and Postgres compilers, and drivers that run queries on both. [Below](#try-the-library) is how to use it before the first release (v0.1.0).

## The CLI

These channels install the same binary once v0.1.0 is released. Until then they install 0.0.0, which prints its version and nothing else, so [build the command from a checkout](/guide/cli#install) to use it.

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

The library is split by job. Each name is reserved on crates.io at 0.0.0, which has no API. In the repository, the crates marked "Works" run queries today.

| Crate | What it is | In the repository |
| --- | --- | --- |
| `kiseri` | The query builders, the `Dialect` traits and the default compiler, rows, transactions, and the driver traits. It names no database. The schema builders, schema introspection, and the migrator. Plugins (`WithSchema`, `CamelCase`, `ParseJsonResults`, `DeduplicateJoins`) | Works |
| `kiseri-sqlite` | The SQLite dialect and its driver, on `rusqlite` | Works |
| `kiseri-postgres` | The PostgreSQL dialect and its driver, on `tokio-postgres`, with the async runtime of your choice | Works |
| `kiseri-macros` | `#[derive(FromRow)]` and `migrations!`, re-exported by `kiseri` with the `macros` feature | Works |
| `kiseri-turso` | Turso driver, on `turso` (Turso's Rust rewrite of SQLite), embedded databases | No API yet |
| `kiseri-libsql` | libSQL driver, on `libsql`, for remote Turso Cloud databases | No API yet |
| `kiseri-cli` | The `kiseri` command: migrations, seeds, database commands, and one-off queries. Also a library, so your own CLI can take its commands | Works. See [the `kiseri` command](/guide/cli) |

## Try the library

`cargo add kiseri` gets 0.0.0 from crates.io, which has no API. Use a checkout of the repository instead. A `git = "..."` dependency does not work: the repository uses Git's SHA-256 object format, and Cargo can fetch only SHA-1 repositories. Clone it next to your project with Git 2.29 or later:

```sh
git clone https://github.com/riipandi/kiseri
```

Then add `kiseri` and the driver for your database as path dependencies. Check out a tag or commit in the clone if you do not want a moving target, because names and signatures can change:

```toml title="Cargo.toml"
[dependencies]
kiseri = { path = "../kiseri/crates/kiseri", features = ["macros", "json", "uuid", "jiff"] }
kiseri-sqlite = { path = "../kiseri/crates/kiseri-sqlite", features = ["json", "uuid", "jiff"] }
```

For Postgres, swap the driver. It runs on tokio by default (`runtime-tokio`), so add tokio for your `main`. The SQLite driver runs on a thread of its own and needs no async runtime:

```toml title="Cargo.toml"
[dependencies]
kiseri = { path = "../kiseri/crates/kiseri", features = ["macros", "json", "uuid", "jiff"] }
kiseri-postgres = { path = "../kiseri/crates/kiseri-postgres", features = ["json", "uuid", "jiff"] }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

Kiseri needs Rust 1.100 or later. Watch the [releases](https://github.com/riipandi/kiseri/releases) for the first one that ships the API.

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
| `kiseri` | `macros` | `#[derive(FromRow)]` and `migrations!`, which embeds a folder of [migrations](/guide/migrations/rust#embed-a-folder-with-migrations). The derive's `#[kiseri(json)]` field attribute also needs `json` |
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
