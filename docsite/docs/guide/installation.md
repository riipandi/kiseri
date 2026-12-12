---
title: Installation
description: Install the kiseri command and see which crates make up the library.
---

# Installation

Kiseri is unreleased. The published crates (0.0.0) have no API, and the binary prints its version and nothing else. The query builder exists in the repository and compiles queries without running them; [below](#try-the-query-builder) is how to try it. This page lists what exists so you can follow the project.

## The CLI

Install the `kiseri` command with one of these. Every channel installs the same binary.

```sh
brew install riipandi/tap/kiseri   # Homebrew (macOS, Linux)
cargo binstall kiseri-cli          # prebuilt binary through cargo-binstall
cargo install kiseri-cli           # build from source
```

Check the install:

```sh
kiseri --version
```

The command has no subcommands yet. Migrations, seeds, and one-off queries are on the [roadmap](/guide/roadmap).

## The crates

The library is split by job. Each name is reserved on crates.io at 0.0.0, which has no API. In the repository, `kiseri` has the query builder and the compilers; the other crates have no API yet.

| Crate | What it is |
| --- | --- |
| `kiseri` | The query and schema builders, the compiler for each dialect (SQLite, Postgres), plugins, and the migrator |
| `kiseri-sqlite` | SQLite driver, on `rusqlite` |
| `kiseri-macros` | `#[derive(FromRow)]` and the `migrations!` macro, re-exported by `kiseri` |
| `kiseri-turso` | Turso driver, on `turso` (Turso's Rust rewrite of SQLite), embedded databases |
| `kiseri-libsql` | libSQL driver, on `libsql`, for remote Turso Cloud databases |
| `kiseri-postgres` | PostgreSQL driver, on `tokio-postgres` |
| `kiseri-cli` | The `kiseri` command: migrations, seeds, and one-off queries |

## Try the query builder

`cargo add kiseri` gets 0.0.0 from crates.io, which has no API. To try the builder, depend on the repository instead:

```toml
[dependencies]
kiseri = { git = "https://github.com/riipandi/kiseri" }
```

Or point at a local checkout with `kiseri = { path = "../kiseri/crates/kiseri" }`. This is compile-only: you can build queries and read their SQL and parameters, and nothing runs against a database until the drivers land. The [query builder](/guide/query-builder) page shows what compiles. Names and signatures can change, so pin a revision (`rev = "..."`) if you do not want a moving target. Watch the [releases](https://github.com/riipandi/kiseri/releases) for the first one that ships the API.
