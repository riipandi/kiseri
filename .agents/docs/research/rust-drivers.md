# Rust drivers and support libraries

updated: 2026-12-11T23:00:00+07:00

Versions from the crates.io API on 2026-12-11; sources unpacked and built on aarch64-apple-darwin with Rust 1.100.1 (scratch, not in the repo). Every crate below has an MSRV at or under the workspace's `1.100` (highest: `async-sqlite` 1.95, `rusqlite` and `uuid` 1.89). Not run against a live Postgres; the Linux glibc 2.17 target was not built.

## Postgres

| Item | Facts |
| --- | --- |
| `tokio-postgres` 0.7.19 (2026-12-03) | MSRV 1.85, MIT OR Apache-2.0. Features `with-uuid-1`, `with-chrono-0_4`, `with-time-0_3`, `with-jiff-1`, `with-serde_json-1`. |
| Streaming | `query_raw` returns a `RowStream`, but the server sends every row. Real cursors: `Transaction::bind`, then `query_portal_raw(&portal, max_rows)` (`transaction.rs:214-262`); portals live only inside a transaction. |
| Cancel | `Client::cancel_token()` (`client.rs:721`); `cancel_query` needs the `runtime` feature, `cancel_query_raw(stream, tls)` does not. |
| Parameters | Binary by default; `ToSql::encode_format` can pick text per value (`postgres-types` `lib.rs:940`). `query_typed(sql, &[(&(dyn ToSql + Sync), Type)])` skips the prepare round trip (`client.rs:442`). |
| Without tokio's runtime | `default-features = false` drops `runtime` (`tokio/net`, `tokio/time`) and `connect`; `Config::connect_raw(stream, tls)` takes any tokio-io stream (`config.rs:740`), and `Connection` is a plain future. Built and run by kiseri's `SmolRuntime` and its conformance suite on `async_io::block_on` (`architecture.md`, D67). tokio stays a dependency for its io traits. |
| TLS | `tokio-postgres-rustls` 0.14.0 (pick `ring` or `aws-lc-rs`); `postgres-native-tls` 0.5.3 enables the `runtime` feature through its dependency; `MakeTlsConnect` is behind that feature, so kiseri's `tls` feature turns it on (D67). |
| Pools | `deadpool-postgres` 0.15.0 (2026-12-02, active, statement cache, tokio only: `tokio::spawn` at `lib.rs:37,221`); `bb8-postgres` 0.9.0 (2024-12-09, adapter a year old); hand-rolled (a semaphore plus `Mutex<Vec<Client>>`, about 150 lines, the only runtime-neutral route). |

Traps:

- `i64` binds only to `INT8` (`postgres-types` `lib.rs:1222`). A closed `Value` bound against an `int4` parameter fails, so kiseri needs its own `ToSql for Value` that matches on the server's `Type` and accepts every type. Read from source only.
- `tokio_postgres::Transaction<'a>` borrows `&'a mut Client`, and its rollback-on-drop goes through a `#[doc(hidden)]` method (`client.rs:775`). A guard that owns a boxed connection cannot hold it: drive `BEGIN`/`COMMIT` with `batch_execute` and queue the rollback, as D6 says.

## SQLite

| Item | Facts |
| --- | --- |
| `rusqlite` 0.44.0 (2026-12-10) | MSRV 1.89, MIT, synchronous; `Connection` is `Send`, not `Sync` (`lib.rs:337`). Four breaking releases since October. Bundled SQLite 3.55.0 through `libsqlite3-sys` 0.41.0 (`links = "sqlite3"`). |
| 0.44.0 changes | `ToSql` became `fn to_sql(&self, a: Assign) -> Result<()>` (`types/to_sql.rs:11`): convert `Value` to `rusqlite::types::Value` and bind with `params_from_iter` (`params.rs:428`) instead of implementing it. The `chrono` feature is deprecated ("use jiff or time instead", `types/mod.rs:86`). |
| Cancel | `get_interrupt_handle()` returns a `Send + Sync` `InterruptHandle` (`lib.rs:1329-1345`). |
| Metadata | `column_decltype` feature: `Column::decl_type()` (`column.rs:10-29`); `hooks` feature: commit, rollback, update hooks. |
| Wrappers | `tokio-rusqlite` 0.10.0 and `async-sqlite` 0.8.0 both pin `rusqlite ^0.43`, which fails to resolve beside 0.44 (two crates link `sqlite3`), and neither streams rows. |

The worker kiseri needs: a `std::thread` owns the `Connection`; commands arrive as `Box<dyn FnOnce(&mut Connection) + Send>` over `std::sync::mpsc`; replies go through a oneshot; rows stream through a bounded channel. Runtime-neutral pieces: `futures-channel` 0.3.34 oneshot, `oneshot` 0.2.1, `flume` 0.12.0, `async-channel` 2.5.0, or `tokio::sync` (documented as runtime-agnostic, feature `sync` only).

`rusqlite` with `bundled` and `turso` link into one binary without clashes: built and run together (SQLite 3.55.0 and 3.50.4), one `_sqlite3_open` symbol, because `turso` is pure Rust with no `links` key. Not checked for `libsql`, whose `libsql-ffi` compiles a C SQLite fork.

## Turso

| | `turso` | `libsql` |
| --- | --- | --- |
| Latest | 0.8.4 (2026-11-20); 0.9.0-pre.9 (2026-12-07) | 0.10.0 (2026-10-13) |
| Status | "not yet 1.0", in production at several organizations; partial 3.50.4 parity (`COMPAT.md`) | maintained; new features go to Turso |
| Runtime | runtime-neutral: tokio only behind the optional `sync` feature (`Cargo.toml` 36-50); ran under a `std` `block_on` with no tokio in the tree | tokio |
| API | `Builder::new_local(path).build().await`, `db.connect()?`, `execute`, `query`, `prepare`, `rows.next().await`, `row.get_value(i)`; `Value` is `Null`, `Integer`, `Real`, `Text`, `Blob`; `Statement::columns()` with `decl_type()` | `new_local`, `new_remote(url, token)`, embedded replicas |
| Transactions | `Connection::transaction()` with `TransactionBehavior`; drop rolls back | |
| Savepoints | no helper ("we don't have support for savepoints yet", `transaction.rs:543`); `COMPAT.md` lists `SAVEPOINT` and `RELEASE` as SQL | |
| Cancel | none in 0.8.4; 0.9.0-pre adds `interrupt()` and `set_query_timeout` (`connection.rs:526-560`) | |
| Remote | `sync` feature replicates a local file to Turso Cloud (push, pull); it does not run SQL on a remote server | remote SQL over HTTP/Hrana |

Traps:

- 0.8.4 does not build with default features on Rust 1.100.1 (E0308 in `turso_core` `index_method/fts/directory.rs:345`, upstream issue #12747). `default-features = false` builds, and also removes the `mimalloc` global allocator the default feature installs into the whole binary. 0.9.0-pre.9 builds with defaults.
- A second write on a connection returns `SQLITE_BUSY` while a write statement is still being read (`COMPAT.md` 160-180), including `SAVEPOINT`: an `INSERT ... RETURNING` stream must be drained before the next write. A write dropped half-way makes the transaction rollback-only (192-202).

## Support libraries

| Area | Crate | Version (date) | Note |
| --- | --- | --- | --- |
| CLI | `clap` (approved) | 4.6.10 (2026-11-24) | `derive` is not a default feature; `clap_derive` needs `syn ^3` |
| Completions | `clap_complete` | 4.6.12 | static `generate` is stable; Homebrew can call a `completions` subcommand; the formula installs only the binary today |
| Proc macros | `syn` 3.0.10, `quote` 1.0.47, `proc-macro2` 1.0.107 | | `syn` 3 (2026-07-18) breaks the AST; clap and thiserror already use it, so a kiseri macro crate on 3 shares one compiled `syn` |
| Errors | `thiserror` | 2.0.21 | on `syn ^3`; the alternative is about 50 hand-written lines |
| Dates | `jiff` 1.1.1, `time` 0.3.55, `chrono` 0.4.46 | | jiff and time work in both drivers; chrono is deprecated in rusqlite 0.44; turso has no date type |
| UUID, JSON | `uuid` 1.29.3, `serde_json` 1.0.157 | | both drivers have features for them |
| Config | `toml` 1.2.3, `serde` 1.0.230, `dotenvy` 0.15.7 | | dotenvy's last release is 2023-03-22 (repo still active) |
| Checksums | `sha2` | 0.11.3 | SHA-384 (SQLx) or SHA-256 |
| Logging | `tracing` 0.1.44, `log` 0.4.35 | | tokio-postgres logs through `log`; turso and deadpool through `tracing` |
| Tests | `insta` 1.49.0; `testcontainers` 0.28.0 | | the repo already has `compose.yaml` and a Postgres CI service, so testcontainers adds nothing |

## Gating a runtime behind features

- SQLx exposes additive `runtime-*` features, dispatches at runtime (`Handle::try_current()`), and panics with none enabled (`sqlx-core/src/rt/mod.rs:164-170`).
- Cargo unifies features across the graph and advises against mutually exclusive ones (they break `--all-features` and docs.rs).
- Every maintained Postgres pool is tokio-bound at the Postgres layer; the generic `deadpool` core is not, so a tokio-free Postgres build is `deadpool`'s core plus a manager of one's own (D67).

## Verdicts

| Item | Verdict | Why |
| --- | --- | --- |
| `tokio-postgres` with `default-features = false` plus explicit features | adopt | keeps the runtime choice open and avoids dragging `net`/`time` |
| Own `ToSql for Value` matching the server type | adopt | `i64` binds only to `INT8` |
| `deadpool-postgres` | dropped (`architecture.md`, D67; was adopted in D2) | calls `tokio::spawn`, so it ties Postgres to tokio |
| `deadpool` (core, no runtime) | adopt (`architecture.md`, D67) | the pool kiseri's own `Manager` plugs into; its timeouts need a runtime enum, so the wait timeout is raced against `Runtime::sleep` instead |
| Hand-rolled SQLite worker over a wrapper crate | adopt | wrappers trail rusqlite and do not stream |
| `turso` with `default-features = false`, exact pin | adopt | the default build is broken and installs a global allocator |
| `libsql` | adopt in its own crate, deferred (D1, D2) | only for remote SQL |
| `syn` 3 for the macro crate | adopt | shared with clap |
| `chrono` as the date type | reject | deprecated in rusqlite 0.44 |
| `testcontainers` | reject | compose and the CI service already cover it |
