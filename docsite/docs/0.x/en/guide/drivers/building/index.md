---
title: Building your driver
description: "What to implement to run Kiseri on a database it does not support yet: a driver for the connection, a dialect for the SQL, and the conformance suite to check them."
---

# Building your driver

:::warning Unreleased
The traits on these pages exist in the repository, and the SQLite and Postgres crates are built on them. Nothing is released yet, so names and signatures can change before v0.1.0. The code blocks are sketches, not finished drivers: each lists what you fill in.
:::

Kiseri runs on a database through two pieces that you write for it, and the core crate depends on neither. A **driver** opens connections and runs compiled queries on them. A **dialect** ties the driver to the SQL of the database: how a placeholder and an identifier are written, which features it has, and how to read its tables. `Kiseri::new` takes the dialect and asks it for everything else.

| Piece | Traits | What it does | Page |
| --- | --- | --- | --- |
| Driver | `Driver`, `DatabaseConnection`, `QueryResult` (all in `kiseri::driver`) | Hands out connections, and runs one `CompiledQuery` on a connection: rows, counts, a stream, a transaction | [The driver contracts](/guide/drivers/building/driver) |
| Dialect | `Dialect` (in `kiseri::dialect`), `QueryCompiler` or `DefaultQueryCompiler` (in `kiseri::query_compiler`), `DialectAdapter`, `DatabaseIntrospector` (in `kiseri::introspection`) | Writes the SQL, states what the database supports, and reads its schema | [The dialect](/guide/drivers/building/dialect) |
| Tests | `Harness` and `conformance_tests!` from `kiseri-conformance` | Runs the behavior every official driver passes | [Testing a driver](/guide/drivers/building/testing) |

## How the pieces meet

A query goes through four steps, and each step is one of your pieces:

1. The builder produces a tree, and the dialect's compiler turns it into a `CompiledQuery`: SQL text, the `parameters` in placeholder order, and the tree it came from.
2. The executor asks the dialect's driver for a connection with `acquire_connection`.
3. It calls `before_query`, then `execute_query` or `stream_query`, and hands the `QueryResult` or the chunks back to the caller.
4. It returns the connection with `release_connection`, or, when the caller dropped the query before it finished, gives it to `abort_query`.

The core never opens a socket and never starts a thread or a timer. Everything that needs the outside world, including a timeout, belongs to your driver.

## Where the code goes

Follow the layout of the official crates: one crate for the database, with the dialect always built and the driver behind a default Cargo feature named `driver`. A user who sets `default-features = false` then gets the dialect alone, which is what `compile_only()` needs and builds without your client library. Forward the `json`, `uuid`, and `jiff` features to the features of `kiseri` of the same name, since they add `Value` variants.

```toml
[dependencies]
kiseri = { path = "../kiseri/crates/kiseri" }

[features]
default = ["driver"]
driver = []
json = ["kiseri/json"]
uuid = ["kiseri/uuid"]
jiff = ["kiseri/jiff"]
```

The `kiseri` path is a checkout of the repository, because [Installation](/guide/installation#try-the-library) explains why nothing is published yet.

If your database speaks the SQL of one that already has a dialect, reuse it: the SQLite dialect is available without its driver for exactly this reason. Take its compiler, adapter, and introspector, and add your driver.
