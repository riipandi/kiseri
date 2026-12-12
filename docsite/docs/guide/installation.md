---
title: Installation
description: Install the kiseri command and see which crates make up the library.
---

# Installation

Kiseri is an early scaffold. Installing it today gives you a binary that prints its version and crates with no API. This page lists what exists so you can follow the project.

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

The library is split by job. Each name is reserved on crates.io; none has an API yet.

| Crate | What it is |
| --- | --- |
| `kiseri` | The query and schema builders, the compiler for each dialect (SQLite, Postgres), plugins, and the migrator |
| `kiseri-sqlite` | SQLite driver, on `rusqlite` |
| `kiseri-macros` | `#[derive(FromRow)]` and the `migrations!` macro, re-exported by `kiseri` |
| `kiseri-turso` | Turso driver, on `turso` (Turso's Rust rewrite of SQLite), embedded databases |
| `kiseri-libsql` | libSQL driver, on `libsql`, for remote Turso Cloud databases |
| `kiseri-postgres` | PostgreSQL driver, on `tokio-postgres` |
| `kiseri-cli` | The `kiseri` command: migrations, seeds, and one-off queries |

Adding `kiseri` to a project today does nothing useful. Watch the [releases](https://github.com/riipandi/kiseri/releases) for the first one that ships an API.
