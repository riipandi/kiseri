---
title: Turso driver
description: Open an embedded Turso database, encrypt it, run it with MVCC, sync it with Turso Cloud, and know where it differs from SQLite.
---

# Turso driver

`kiseri-turso` runs Kiseri on an embedded Turso database, a file or memory inside your process. Turso is a rewrite of SQLite in Rust, so there is no C library to build, and the crate needs no async runtime. It takes the SQLite dialect from `kiseri-sqlite` without `rusqlite` and re-exports it as `SqliteDialect`, so one dependency is enough.

:::warning Ships in v0.2.0
The crate is in the repository and passes the whole driver suite, but it is not on crates.io until v0.2.0. Turso calls its engine a beta, and `kiseri-turso` pins it to an exact pre-release.
:::

## Install

```toml
[dependencies]
kiseri = "0.1"
kiseri-turso = "0.2"
```

`json`, `uuid`, and `jiff` forward to the features of `kiseri` of the same name, as in [`kiseri-sqlite`](/guide/installation#features). The `sync` feature turns on [sync with Turso Cloud](#sync-with-turso-cloud). It is off by default, because it adds `tokio`, `hyper`, and `rustls`.

## Supported versions {#supported-versions}

`kiseri-turso` depends on `turso` at the exact version `=0.9.0-pre.10`, the first release that can interrupt a running statement. The engine is Turso's own beta, and its release notes, not Kiseri's, say what changed in it. Kiseri sets no minimum and checks no version at run time. CI runs the shared driver suite against that version on memory and on a file, and the sync tests against a local sync server of the release `v0.9.0-pre.9`.

## Open a database

```rust
use kiseri::Kiseri;
use kiseri_turso::{SqliteDialect, TursoDriver};

let file = TursoDriver::open("hogwarts.db").await?;
let db = Kiseri::new(SqliteDialect::new(file));

let memory = TursoDriver::in_memory()
    .await?
    .acquire_timeout(std::time::Duration::from_secs(1));
let scratch = Kiseri::new(SqliteDialect::new(memory));
```

| Constructor | What it does |
| --- | --- |
| `TursoDriver::open(path)` | Opens the database file at `path` and creates it when it does not exist |
| `TursoDriver::in_memory()` | Opens a private in-memory database. It lives as long as the driver and its clones |
| `TursoDriver::builder(path)` | The same open with options: [`encryption`](#encryption), [`mvcc`](#mvcc), and [`sync`](#sync-with-turso-cloud). `build().await` opens it |
| `.acquire_timeout(duration)` | How long a caller waits for the connection before getting `Error::ConnectionBusy`. The default is 5 seconds |

`open` and `in_memory` are `async`, because the engine waits on I/O to open a file. They need no runtime: any executor works.

## One connection on its own thread

A statement that does no I/O never gives control back to an async executor, so the only way to stop it is to interrupt it from another thread. The driver keeps its one connection on a thread of its own (named `kiseri-turso`) for that reason. A query's future waits for the reply without blocking your executor. A second caller waits for the connection, and gets `Error::ConnectionBusy` when the acquire timeout passes first.

When a query's future or stream is dropped in the middle, `CancelQuery` and `KillSession` both call the engine's interrupt, and `IgnoreQuery` lets the statement finish. An interrupted write inside a transaction rolls back that statement only; the later `commit` fails, and the driver reports `Error::TransactionAborted`. See [Cancellation](/guide/operations/cancellation).

## Where it differs from SQLite

Queries compile to the same SQL as on SQLite, and values are stored the same way ([How SQLite stores values](/guide/drivers/official/sqlite#how-sqlite-stores-values)). These differences reach your code:

- **Errors carry no result code.** `DatabaseError::code()` is always `None`, because the `turso` crate keeps only the message. The `kind()` of a constraint failure (unique, foreign key, not null, check) is read from the message, and a primary key violation reads as a unique one. See [Errors](/guide/operations/errors).
- **A text with a second statement is refused.** Turso runs the first statement of a string and drops the rest without an error, so the driver scans the text first and fails with `Multiple statements provided`, as `kiseri-sqlite` does. The `begin ... end` body of a `create trigger` may hold `;`.
- **Transaction settings are ignored.** The isolation level and the access mode have no effect, as on SQLite.
- **Foreign keys are off by default**, as on SQLite. Run `pragma foreign_keys = on` on the connection if you want them.
- **A failed statement leaves the transaction open**, so roll back or use a savepoint, as you would on SQLite.

## Encryption

`encryption(cipher, hex_key)` creates and opens a file encrypted at rest:

```rust
let key = std::env::var("HOGWARTS_DB_KEY")?; // 64 hex digits for aegis256
let driver = TursoDriver::builder("hogwarts.db")
    .encryption("aegis256", key)
    .build()
    .await?;
```

The ciphers are `aegis128l`, `aegis128x2`, `aegis128x4`, `aegis256`, `aegis256x2`, `aegis256x4`, `aes128gcm`, and `aes256gcm`. A 128-bit cipher takes a key of 32 hex digits and a 256-bit one takes 64. The cipher is a string that the engine checks, so a cipher Turso adds works without a new release here.

Every problem with the cipher or the key is an error from `build`, never from a later query: an unknown cipher, a key of the wrong length or not in hex, a key that does not open the file, or a file written with another cipher. Kiseri checks the key itself before the engine sees it (hex digits in whole bytes, and the length the cipher needs), and a bad key fails with a fixed message that holds no part of it. The builder's `Debug` output leaves the key out, and no error of the crate repeats it.

Turso calls this feature experimental, and it has limits you should know before you use it:

- The file header is not encrypted.
- You cannot rotate the key, and you cannot encrypt a plain file in place. Create the file encrypted.
- Turso does not store the key. Keep it somewhere else, because a lost key means a lost file.
- The builder wipes the key from memory when it is dropped without `build`. `build` hands the key string to the engine without a second copy, and the engine keeps copies of its own that it does not wipe (an upstream bug, [tursodatabase/turso#12841](https://github.com/tursodatabase/turso/issues/12841)), so the key can outlive the builder in the memory of the process.

## MVCC

`mvcc(true)` switches the file to Turso's multi-version concurrency control, so connections can write at the same time:

```rust
let driver = TursoDriver::builder("hogwarts.db").mvcc(true).build().await?;
```

You start a concurrent transaction with raw SQL, `begin concurrent`, because Kiseri begins its own transactions with a plain `begin`. Two writers that change different rows both commit. Two that change the same row get an `Error::Database` of kind `Other` with the message `Write-write conflict`, and the loser's transaction is gone. Kiseri has no error kind for this, so match on the message.

The mode is stored in the file. The file stays MVCC when you reopen it without this option, a `-log` file appears beside it, and stock SQLite cannot read it. Without the option, `begin concurrent` fails.

## Sync with Turso Cloud

The `sync` feature makes a local file a replica of a remote Turso database:

```rust
use kiseri_turso::TursoDriver;

let token = std::env::var("TURSO_AUTH_TOKEN")?;
let driver = TursoDriver::builder("hogwarts.db")
    .sync("libsql://hogwarts-albus.turso.io", token)
    .pull_timeout(std::time::Duration::from_secs(60))
    .build()
    .await?;
let sync = driver.sync().expect("built with sync");
sync.pull().await?;
// ... run queries through the driver, then send them:
sync.push().await?;
```

`driver.sync()` returns a `TursoSync` handle with four calls:

| Call | What it does |
| --- | --- |
| `pull()` | Brings in the remote changes. It returns `true` when something came in |
| `push()` | Sends your local changes. Nothing leaves the machine until you call it |
| `checkpoint()` | Moves the write-ahead log into the database file |
| `stats()` | Counters of the sync state (`DatabaseSyncStats`) |

If the file is empty, `build` downloads the remote database into it.

These rules matter in practice:

- `push` sends the changes as statements, so when two replicas change the same row, the last push wins.
- A `pull` or `checkpoint` waits for a transaction that is open on the file, so end it first.
- `pull_timeout` (30 seconds by default, and `Duration::MAX` for no bound) limits how long a `pull` waits. Past it, `pull` returns an `Error::Driver` that names the open write. The engine cannot be stopped halfway, so its call keeps running, and every sync call fails within 25 ms with an `Error::Driver` until it ends. `checkpoint`, `push`, and `stats` have no timeout of their own.
- A synced file cannot also be encrypted or use MVCC. `build` fails for the combination.
- Every failure of the sync client is an `Error::Driver`. The builder's `Debug` output and the errors leave the token and the URL out.
- The sync client sleeps with tokio's timer, so each call runs on a thread of its own under a runtime of the crate's. You need no tokio runtime yourself, but the feature adds `tokio` to your build.

Turso calls its sync a beta. The tests run against a local sync server (the `tursodb` binary of Turso's own release), never against Turso Cloud, so what the cloud adds on top, such as authentication, is not covered.

## Known limits

Kiseri does not emit these, but you can reach them with [raw SQL](/guide/query-builder/raw-sql), and they differ from SQLite:

- `create trigger ... instead of` is rejected.
- `without rowid` tables need an experimental flag, and then accept only inserts and selects.
- `attach`, an in-place `vacuum`, `auto_vacuum`, and materialized views need their experimental flag. `vacuum` on a memory database fails.
- A write statement that starts while another write is still running on the same connection returns `Busy`.
- `journal_mode` other than WAL is ignored without an error, `locking_mode` other than `exclusive` fails, and `query_only = on` fails (use `= 1`).
- `load_extension` is disabled, and SQLite's loadable extensions and FTS3 to FTS5 do not exist in this build.
- Custom `collate` functions beyond `binary`, `nocase`, and `rtrim` do not exist.
- An `insert` into a view fails with `no such table` where SQLite says the view cannot be modified.
- Text must be valid UTF-8. Invalid bytes become U+FFFD.

The [Turso compatibility page](https://github.com/tursodatabase/turso/blob/main/COMPAT.md) lists the rest.
