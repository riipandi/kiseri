# kiseri-turso

Run [Kiseri](https://crates.io/crates/kiseri) on Turso, in a database file or in memory, inside your own process. It is built on [`turso`](https://crates.io/crates/turso), Turso's Rust rewrite of SQLite, so there is no C library to build and no async runtime.

> **Status:** early development (v0.2.0 is the first release of this crate). The `turso` engine is itself a beta, and this crate pins it to an exact pre-release, `=0.9.0-pre.10`, the first version that can interrupt a running statement. Its tests run against real Turso databases, but it has not been proven in production.

## Install

Queries compile with the SQLite compiler, which this crate builds without `rusqlite` and re-exports as `SqliteDialect`, so one dependency is enough.

```toml
[dependencies]
kiseri = "0.8"
kiseri-turso = "0.8"
```

## Quick usage

```rust
use kiseri::Kiseri;
use kiseri_turso::{SqliteDialect, TursoDriver};

let db = Kiseri::new(SqliteDialect::new(TursoDriver::open("hogwarts.db").await?));
let gryffindor = db
    .select_from("wizard")
    .select(["first_name", "last_name"])
    .and_where("house_id", "=", 1)
    .execute()
    .await?;
```

`TursoDriver::in_memory()` opens a private in-memory database.

## What you can rely on

- Queries run on a thread of their own, so any executor works, and a query you drop is interrupted. The driver holds one connection, so a second caller waits its turn and fails after five seconds by default. See the [Turso driver guide](https://riipandi.github.io/kiseri/guide/drivers/official/turso).
- Transactions and savepoints roll back on their own when you drop them before they end, and large results stream in small chunks. See [transactions](https://riipandi.github.io/kiseri/guide/transactions) and [streaming](https://riipandi.github.io/kiseri/guide/running-queries/streams).
- Text with a second statement is refused, because Turso would run the first and quietly drop the rest.

## Encryption, MVCC, and sync

Turso calls these experimental or beta, and the [driver guide](https://riipandi.github.io/kiseri/guide/drivers/official/turso) covers each.

- Encryption at rest creates and opens an encrypted file with a key you give. The file header stays readable, the key cannot be changed later, and the engine may leave copies of the key in memory.
- MVCC lets several connections write at the same time. A file switched to it can no longer be read by stock SQLite.
- Sync, behind the `sync` feature, keeps a local file as a replica of a remote Turso database. Changes leave only when you push, and the last push wins. A synced file cannot also be encrypted or use MVCC.

## Features

- `sync`: Turso Cloud sync. It is off by default because it adds `tokio`, `hyper`, and `rustls`.
- `json`, `uuid`, `jiff`: store JSON, UUID, and date and time values.

## Learn more

- The [Turso driver guide](https://riipandi.github.io/kiseri/guide/drivers/official/turso), the [Kiseri docs](https://riipandi.github.io/kiseri/), and the [API reference](https://docs.rs/kiseri-turso) on docs.rs.
- [Examples](https://riipandi.github.io/kiseri/guide/examples): sixteen small programs you can run from a checkout. They use SQLite and Postgres.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
