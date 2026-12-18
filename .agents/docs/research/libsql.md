# libSQL driver (`libsql` crate)

updated: 2026-12-18T11:17:08+07:00

Versions from the crates.io API on 2026-12-18. Sources: `libsql` 0.10.0 and `libsql-hrana` 0.10.0 from the registry (the locked version wins), `tursodatabase/libsql` `main` at `ebdb7b6` (2026-12-16) for the server and for unreleased changes. Built and run on aarch64-apple-darwin with Rust 1.100.0; one build on 1.89.0 and one on Linux x86_64 (Docker `rust:1`, glibc target via `cargo zigbuild`). Servers: Homebrew `sqld 0.24.32` and the image `ghcr.io/tursodatabase/libsql-server:latest` (`sqld 0.24.33 (ebdb7b6d 2026-12-16)`, SQLite 3.47.0). Never run against Turso Cloud: everything about Cloud below comes from its docs and is marked so. The experiments and the draft driver (`proto/`) lived in a session scratch directory outside the repo and are not kept. The owner's picks on the open questions are recorded in plan-00017.

## Answer in short

- A `kiseri-libsql` on `libsql` 0.10.0 with `default-features = false, features = ["remote"]` works. A scratch driver (about 270 lines) with Kiseri's SQLite compiler passes 106 of the 113 shared conformance cases against a local `sqld` on the first run (JSON, UUID, and jiff included). The seven failures are listed under "Conformance".
- The crate is tokio-only (panics without a reactor), speaks Hrana v3 over HTTP/1.1 (no WebSocket), has no cancel, no timeouts, and no extended SQLite codes in its errors. Five traps need driver code: a stream that goes stale after 10 s, a client that rewrites SQL, a silent first-statement-only rule, `temp` objects refused, and an error type whose payload cannot be downcast.
- Embedded or embedded-replica use needs `libsql`'s `core` feature, whose C SQLite fork (`libsql-ffi`) cannot link with `rusqlite`'s bundled SQLite (multiple definitions on Linux, silent override on macOS). The CLI ships `kiseri-sqlite`, so `kiseri-libsql` must be remote-only.
- `libsql` 0.10.0's TLS stack (`hyper-rustls` 0.25, `rustls` 0.22.4, `rustls-webpki` 0.102.8, `h2` 0.3.27) has 8 open RustSec advisories today; `main` already moved to `rustls` 0.23 and `hyper` 1.13, unreleased. A driver that lets the user bring the connector (like `kiseri-postgres`) keeps those out of the default graph.
- A pure-Rust Turso-team alternative exists and the repo notes do not mention it: `turso_serverless` 0.1.3 (see "Alternatives").

## Releases and status

| | `libsql` | Notes |
| --- | --- | --- |
| Latest | 0.10.0 (2026-10-13), MIT | 0.10.0-pre.1 to pre.4 between 2026-05-27 and 2026-06-02; 0.9.30 on 2026-03-19; 0.9.29 on 2025-11-17; 0.9.2x every 1 to 8 weeks in 2025. 59 versions, none yanked. About 890,000 recent downloads. |
| `main` | 2026-12-16 `docker: build images on debian trixie`; 2026-12-07 `hyper` 1.13 for the HTTP client; 2026-12-07 post-quantum TLS | Open work after 0.10.0 is unreleased: no 0.10.1 yet. 532 open issues and pull requests. |
| Status | "libSQL is actively maintained, but new features are being developed in Turso" (repo README); the docs page `docs.turso.tech/libsql.md` calls it "production-ready" and "where we started", and recommends Turso Database for new projects | Not archived, no deprecation notice. |
| MSRV | none declared (`Cargo.toml` has no `rust-version`; edition 2021) | `cargo +1.89.0 check` of the `remote` + `tls` graph passed. |
| Server | `libsql-server` (`sqld`) last tagged release 0.24.32 on 2025-02-14; `main` is 0.24.33 and the Docker `latest` image is built from `main` | `libsql-server` itself changed little since (last commit touching it: 2026-05-14). |

The `turso` crate is the Turso team's new line (0.9.0-pre.10 on 2026-12-14); the docs say "use `turso` for local/embedded use or sync" and `libsql` "for remote libSQL databases and existing libSQL codebases" (`docs.turso.tech/sdk/rust/reference.md`, 2026-12-18).

## 1. API shape

| Item | Facts |
| --- | --- |
| Builders | `Builder::new_remote(url: String, auth_token: String)` (`database/builder.rs:128`, feature `remote`); `new_local(path)` (`core`); `new_remote_replica(path, url, token)` (`replication`); `new_local_replica(path)`; `new_synced_database(path, url, token)` (`sync`, the libSQL offline-write mode). `build().await` for `Remote` does no I/O: it builds a connector (`database/builder.rs:801-837`). |
| `Database` / `Connection` | Both `Send + Sync` (compile-checked in scratch); `Connection` is `Clone` over `Arc<dyn Conn + Send + Sync>` (`connection.rs:133`); the futures of `query`/`next` are `Send`. |
| What a remote `Connection` is | One Hrana stream, shared by every clone: `HttpConnection { conn_stream: HranaStream }` (`hrana/connection.rs`), serialized by a `tokio::sync::Mutex` (`hrana/stream.rs`). `Database::connect()` builds a new `HttpSender`, so a new `hyper::Client` with its own HTTP connection pool (`hrana/hyper.rs:48`, `database.rs:731-745`). No pooling of connections in the crate: a pool is the driver's job. |
| Runtime | tokio only. `hyper` 0.14 with `runtime` and a tokio `TcpStream`; `Handle::try_current()` for the drop-time close and rollback (`hrana/hyper.rs:120,194`). Polled by a hand-written `block_on` it panics: `there is no reactor running, must be called from the context of a Tokio 1.x runtime` (scratch). `libsql` itself enables only tokio `sync`; `hyper` brings `net` and `time`. |
| Wire | HTTP/1.1 only (`enable_http1()`, `database.rs:773`); `POST {base}/v3/pipeline` and `/v3/cursor` (`hrana/stream.rs:476`); `libsql://` is rewritten to `https://` (`util/mod.rs`). No WebSocket and no HTTP/2. Header `x-libsql-client-version`; `Builder::namespace(ns)` adds `x-namespace`. |
| TLS | Feature `tls` (default) pulls `hyper-rustls` 0.25 with native roots, `rustls` 0.22.4, `ring` (`database.rs:764-775`). Without `tls`, `build()` panics unless the user passes `Builder::connector(...)` (`database.rs:782-784`); the crate doc for `tls` says the opposite (`lib.rs:91`). A connector is any `tower::Service<http::Uri>` whose response is a `hyper` 0.14 `Connection` plus tokio `AsyncRead + AsyncWrite` (`util/http.rs`). Verified: `remote` without `tls` plus `HttpConnector` runs against `sqld` with no `rustls`, `ring`, or `webpki` in the tree. No `native-tls` option. |
| Run a statement | `conn.execute(sql, params) -> u64` (one request: pipeline `[batch, get_autocommit, close]`); `conn.query(sql, params) -> Rows` and `conn.prepare(sql)` (two requests: `describe`, then `/v3/cursor`; `hrana/mod.rs:134,188`; counted with a proxy in scratch). `Statement::column_count()` is known after the `describe`, so `column_count() == 0` can pick `execute` as the `rusqlite` driver does. |
| Rows | Streamed: the cursor body is NDJSON read line by line (`hrana/cursor.rs`), so rows arrive as the server writes them and TCP back-pressure applies. `execute_batch` and the transactional batch are buffered (`BatchRows`, "All rows will be materialized in memory", `connection.rs`). |
| Params and values | `libsql::Value` is `Null`, `Integer(i64)`, `Real(f64)`, `Text`, `Blob` only; no bool, JSON, UUID, or date. Positional and named (`params!`, `named_params!`) bind client-side as Hrana values. Kiseri's `Value` maps exactly as `kiseri-sqlite`'s `to_sql` does (`kiseri-sqlite/src/worker.rs:21-52`). 9223372036854775807, 1e308, `-0.0`, blobs, and NULL round-trip (scratch). |
| Counts | `execute` returns affected rows. After `query`, `conn.changes()` holds them once the rows end (`hrana/mod.rs:233`). `last_insert_rowid()` is a shared atomic, set only by the pipeline path (`hrana/stream.rs`, `batch_inner`): after a cursor read of `insert ... returning` it is stale. That matches Kiseri's SQLite driver, which reports `insert_id` only for a statement with no columns (`kiseri-sqlite/src/worker.rs:89-100`). |
| Column names | `Rows::column_name(i)` from the cursor's step-begin entry; aliases work (`id`, `nm`). `Statement::columns()` gives names only (`decl_type` is `None`, `hrana/hyper.rs` comment "Hrana doesn't return all info"). |
| Client-side SQL parser | Every statement goes through `libsql-sqlite3-parser` 0.13 first (`parser.rs`), which classifies it and, except for one `create table`, sends back `c.to_string()`: the AST printed again (`parser.rs:223`). Seen on the wire: `select count(*) ...` arrives as `SELECT count (*) FROM cnt;`, `is distinct from` as `IS NOT`, `insert or replace` as `REPLACE INTO`, comments dropped. A statement the parser classifies as `None` fails with `unsupported statement`: `create temp table`, `pragma journal_mode = ...`, `vacuum`, unknown pragmas (`parser.rs:72`, `parser.rs:187` for unknown pragmas). A syntax error is raised client-side as `Error::Sqlite3SyntaxError`. |
| Multiple statements | `execute` and `query` run only the first statement and drop the rest without an error (`hrana/mod.rs:138`; scratch: `insert ... 'M1'; insert ... 'M2'` returned `Ok(1)` and stored only `M1`). `execute_batch` takes several and returns rows per statement, with no parameters. |

## 2. Transactions

| Item | Facts |
| --- | --- |
| `conn.transaction()` / `transaction_with_behavior(b)` | Opens a new stream and sends `BEGIN DEFERRED`, `IMMEDIATE`, `EXCLUSIVE`, or `READONLY` (`hrana/transaction.rs:24-31`). `Transaction` derefs to a `Connection` on that stream; `commit(self)` and `rollback(self)` send the end plus `get_autocommit` plus `close` in one request. A nested `transaction()` on a transaction is `todo!()`, a panic (`hrana/hyper.rs:414`). |
| `BEGIN READONLY` | Accepted by `sqld` 0.24.32 but not enforced: an `insert` inside it succeeded (scratch). A Kiseri `AccessMode::ReadOnly` cannot be honored; `Profile::transaction_settings` stays false, as for SQLite. |
| Kiseri's fit | `begin_transaction` can send a plain `begin` through `conn.execute("begin", ())` on the connection's own stream: `is_autocommit()` turns false, later `query` and `execute` calls ride the same baton, and `commit`/`rollback` close the stream. Verified, and the conformance transaction cases pass on it. The `Transaction` type, with its own stream and `Drop`, is not needed. |
| Savepoints | Ordinary statements: `savepoint`, `rollback to`, `release` inside a transaction ran and behaved (scratch; the savepoint cases of the suite pass). |
| A failed statement in a transaction | The transaction goes on (UNIQUE failure, then `select` in the same stream worked), as SQLite: `aborts_after_error: false`. |
| Server limits | A stream with no request for 10 s expires (`libsql-server/src/hrana/http/stream.rs:333`); a transaction older than 5 s can be stolen when another connection wants the write lock (`connection/mod.rs:37`). Both observed: after 11 s idle the next call returned `STREAM_EXPIRED`; with `BEGIN IMMEDIATE` idle for 6 s another connection wrote at once and the holder's `commit` failed with `TRANSACTION_TIMEOUT`. The Turso HTTP reference states the same 5 s and 10 s for Cloud (`docs.turso.tech/sdk/http/reference.md`; not verified on Cloud). A Kiseri transaction that waits on user code for more than a few seconds is lost. |
| Stale stream | After any `query` (cursor) the connection keeps a baton, and the server forgets it after 10 s. Every later call on that `Connection`, `execute` included, then fails with `STREAM_EXPIRED` until `conn.reset().await` is called (`hrana/stream.rs:282,431`; scratch: first call fails, second fails, `reset()` fixes it). The baton is not cleared on the HTTP 400, which returns `HranaError::Api` before the baton is read (`hrana/hyper.rs:85`, `hrana/stream.rs` `send_requests`). The same happens after a server restart (`Received an invalid baton`). An `execute` in autocommit closes its stream, so a connection used only for `execute` does not go stale. A driver must `reset()` a pooled connection after idle time or after any such error. |
| Drop | Dropping a `Transaction` spawns a rollback through `Handle::try_current()` (`hrana/hyper.rs:194`); with no runtime it silently does nothing. Dropping a `Connection` with a baton spawns a `close` request (`stream.rs:446`). Both are best effort and asynchronous; the server ends the stream after 10 s anyway. |
| Network loss | The error is `Hrana("http error: error trying to connect: tcp connect error: Connection refused")` (or `dns error`); a transaction that was open when the server restarted is gone (its insert was not there afterwards) and the baton is invalid. |
| Batch | `execute_transactional_batch(sql)` wraps `begin`/`commit`, rejects explicit transaction statements, and returns rows per statement; no parameters. |

## 3. Cancellation and timeouts

- `Connection::interrupt()` and `busy_timeout()` are no-ops for remote connections; `Statement::interrupt()` returns `Error::Misuse` (`hrana/hyper.rs:206,418`).
- No timeout anywhere: `hyper::Client::builder().build(connector)` sets none (`hrana/hyper.rs:48`), and the default `HttpConnector` has no connect timeout. A user connector can set `set_connect_timeout`; a request timeout has to be wrapped around the future.
- Dropping works, on this server: `sqld` stopped a running statement when the client dropped the cursor response (CPU 72% while it ran, 0% two seconds after the drop; the next query on the same stream took 2 ms). The case: `select count(*)` over a 400,000,000-row recursive CTE, `tokio::time::timeout(4 s)` around `query` plus `next`.
- Details that bite: `query()` returns as soon as the cursor opens, so a timeout around it alone does not fire (857 microseconds in scratch); the work is in `Rows::next()`. A `Rows` that is alive and unread keeps the stream busy, and the next call waits for the whole statement (32 s in scratch).
- A pipeline request dropped half-way inside a transaction (an `execute`) loses the response with the next baton: later calls fail with `Received an invalid baton` and the transaction is gone (scratch). The stream cannot be reused.
- Mapping onto `CancelStrategy`: after a drop, discard the `Connection` (never reuse it): `abort_query(self: Box<Self>, _)` just drops it. `CancelQuery` is what the server does on disconnect, so it works as far as `sqld` goes, for writes too. `IgnoreQuery` cannot be honored: the statement stops when the future drops (the conformance case `ignore_query_lets_the_statement_finish` fails). Making it work means driving each statement in a spawned task whose handle is dropped for `IgnoreQuery` and aborted for `CancelQuery`; that needs tokio's `spawn`. `KillSession` equals `CancelQuery`: there is no session handle to kill, and the server session lingers until its 10 s expiry. Not verified on Turso Cloud (its edge proxy may not forward a disconnect).

## 4. Errors

- `libsql::Error` is `#[non_exhaustive]` and `Send + Sync`. A remote failure is `Error::Hrana(Box<dyn Error + Send + Sync>)` (`errors.rs:31`) holding a `HranaError`, which is in a private module (`lib.rs:178`): it cannot be downcast, and `Error::Hrana` has no `source()`. The driver has only `to_string()` and `{:?}`.
- Shapes seen (scratch, `sqld` 0.24.32 and 0.24.33): from a pipeline call `Hrana: stream error: Error { message: "SQLite error: UNIQUE constraint failed: house.name", code: "SQLITE_CONSTRAINT" }`; from a cursor call `Hrana: cursor error: error at step 0: (error code: SQLITE_CONSTRAINT) SQLite error: UNIQUE constraint failed: house.name`; from `execute_batch` only the message (`Hrana: api error: SQLite error: UNIQUE ...`, the code is dropped in `unwrap_err`, `hrana/mod.rs`); from an HTTP 400 `api error: status=400 Bad Request, body={"message":"The stream has expired due to inactivity","code":"STREAM_EXPIRED"}`.
- Extended codes do not reach the client. The server sends only the primary code name: `sqlite_error_code` maps the `rusqlite::ErrorCode` to a string such as `SQLITE_CONSTRAINT`, and `SQLITE_ERROR` becomes `SQLITE_UNKNOWN` (`libsql-server/src/hrana/stmt.rs:278-305`). So unique, primary key, not null, foreign key, and check failures all carry `SQLITE_CONSTRAINT`; only the message text tells them apart: `UNIQUE constraint failed` (a primary key failure says UNIQUE too), `NOT NULL constraint failed`, `FOREIGN KEY constraint failed`, `CHECK constraint failed: <expr>`, each prefixed `SQLite error: `. Local `libsql` (feature `core`) gives `Error::SqliteFailure(2067, ...)` and `Error::RemoteSqliteFailure(3, 1555, msg)` on a replica write.
- Consequence for `DatabaseErrorKind`: map by message prefix (the draft does; the four kind cases of the suite pass for `kind()`), and report `code()` as the code name. `Profile` needs `unique_violation_code: "SQLITE_CONSTRAINT"`, `primary_key_violation_code: "SQLITE_CONSTRAINT"`, `missing_table_code: "SQLITE_UNKNOWN"`. A different server build may word a message differently: unverified for Turso Cloud.
- Other codes to map: `SQLITE_INTERRUPT` to `Error::Cancelled`; `TRANSACTION_TIMEOUT`, `STREAM_EXPIRED`, `invalid baton` to `Error::TransactionAborted` when a transaction was open; `TRANSACTION_BUSY`, `SQLITE_BUSY` stay `Error::Database` (a driver-level retry is a later question); `RESPONSE_TOO_LARGE`, `BLOCKED`, `PROXY_ERROR` are in the server's table; connection, DNS, and TLS failures are `Hrana("http error: ...")` and go to `Error::Driver`.

## 5. SQLite dialect over remote libSQL

The same compiler as `kiseri-sqlite` (D65). Server SQLite is 3.47.0 in both `sqld` builds tried; Cloud's version is unverified.

| Feature | Result (scratch against `sqld`) |
| --- | --- |
| `returning`, upsert, `insert or replace`, CTE (recursive, `materialized`), window functions and named windows, `filter`, `is distinct from`, `->` and `->>`, JSON functions, `update ... from`, `values`, set operations, `nulls last`, `unixepoch()` | run, through the client rewrite |
| DDL: `create table` (`strict`, generated, collate, check), `create index` with `where`, `alter table` add, drop, rename column, rename table, `drop` | run |
| Introspection: `pragma table_info`, `foreign_key_list`, `index_list`, `user_version`, `sqlite_master`, `explain query plan` | run; the introspection cases pass |
| Savepoints | run inside a transaction |
| `create temp table` / temp view | refused client-side (`unsupported statement`), and `sqld` refuses them too (`parser.rs` comment: "temporary views are bound to a connection and thus disallowed in sqld") |
| `pragma journal_mode = ...`, `vacuum`, unknown pragmas, `attach` | refused or unsupported |
| Several statements in one call | first one runs, the rest are dropped without an error |
| `pragma foreign_keys = on` | not needed: a fresh namespace already enforced a foreign key (the first `insert` with a bad parent failed) |
| `BEGIN IMMEDIATE`, `BEGIN READONLY` | sent; READONLY does not block writes |

## Conformance (scratch driver against `sqld` 0.24.33)

`kiseri-conformance` at the repo head, 113 cases (`json`, `uuid`, and `jiff` on), a fresh `sqld` namespace per case, 8 test threads: 106 pass in 14 s. The cancellation, drop, stream, migration, schema, introspection, typed, and value cases are among the passes. The seven failures:

| Case | Cause | Fix |
| --- | --- | --- |
| `a_second_statement_in_one_query_is_rejected`, `a_raw_statement_creates_a_view_that_reads_back` | the second statement is dropped silently, no error (it does not run, so nothing is damaged) | the driver must detect a second statement (its own scanner, or `libsql-sqlite3-parser` as a new dependency), or the suite learns a Profile field |
| `a_connection_block_pins_one_connection` | uses `create temp table`: refused client-side | a Profile field (the database has no connection-bound state), or a different table in the case |
| `a_unique_violation_maps_to_its_kind`, `a_not_null_violation_maps_to_its_kind` | `DatabaseError::table()` is read from the message in `kiseri-sqlite`; the draft did not copy it | copy `SqliteError::table()` (`crates/kiseri-sqlite/src/error.rs:42`), not a server limit |
| `two_migrators_at_once_apply_each_migration_once` | the SQLite adapter takes no migration lock (`crates/kiseri/src/dialect/dialect_adapter.rs:26-29`: "right for a database whose single connection the migrator already holds"); two streams race and the second `create table` fails | an adapter lock for libSQL (a row in a lock table, or `begin immediate`), plan-00017 T5 picked the lock row (`architecture.md` D75) |
| `ignore_query_lets_the_statement_finish` | the server cancels the statement when the client drops it | a Profile field, or a spawned task per statement |

Not run: the CLI, Turso Cloud, an auth-token path (`sqld` without a JWT key ignores the token; `--auth-jwt-key-file` was not tried).

## 6. Build and packaging

| Item | Facts |
| --- | --- |
| `remote` + `tls` | 108 crates in the normal tree (`tokio` included); clean release build 34 s; a stripped thin-LTO "select 1" binary is 3.8 MB against 0.5 MB for a bare tokio `main`; 4.4 MB for `x86_64-unknown-linux-gnu.2.17` through `cargo zigbuild` (built and a linker warning only); `ring` compiles a little C and asm, no `cmake`. |
| `remote` alone + user connector | 85 crates, no `rustls`, `ring`, or `webpki` (`cargo tree`), built and ran against `sqld` with `hyper`'s `HttpConnector`. |
| Default features (`core`, `replication`, `remote`, `sync`, `tls`) | 187 crates; clean release build 1 min 55 s; 6.4 MB; `libsql-ffi` builds the C fork with `cmake` and `bindgen` (needs `libclang`). |
| License | MIT (all `libsql-*` crates). |
| `links` clash | `libsql-ffi` has no `links` key (cargo resolves), but defines the SQLite symbols. `rusqlite` 0.44 `bundled` (`libsqlite3-sys` 0.41, `links = "sqlite3"`) plus `libsql` `core` in one binary: on Linux (`rust:1`, GNU ld) the link fails with `multiple definition of 'sqlite3_error_offset'` and dozens more; on macOS the linker only warns `duplicate symbol '_sqlite3_vsnprintf'`, and the binary ran with `rusqlite` reporting SQLite 3.47.0, libSQL's, not its bundled 3.55.0. Silent override, so not an option for a binary with `kiseri-sqlite`. With `libsql` `remote` only and `rusqlite` bundled, the binary builds and each reports its own version (3.55.0 locally, 3.47.0 from the server). |
| Feature unification | Any crate in the graph that enables a `libsql` default feature re-enables `core` for the whole build. `kiseri-libsql` must say `default-features = false` and never forward `core`, `replication`, `sync`, or `encryption`. |
| Advisories | `cargo audit` on the `remote` + `tls` graph (2026-12-18): 8 vulnerabilities: `h2` 0.3.27 unbounded empty DATA frames (RUSTSEC, 2026-08-17); `rustls` 0.22.4 `Debug` exposes TLS secrets and a ServerHello downgrade (2026-10-14); `rustls-webpki` 0.102.8, five (2026-03-20 to 2026-10-20: CRL parsing panic, name constraints, distrusted intermediates); plus `rustls-pemfile` unmaintained. All come with `tls`/`hyper` 0.14. `libsql` `main` uses `rustls` 0.23.48 with `aws_lc_rs`, `tokio-rustls` 0.26, `hyper` 1.13, but 0.10.0 ships the old stack. A published `kiseri-libsql` cannot depend on a git revision. |

## 7. `kiseri-libsql` against `kiseri-turso`

| | `kiseri-turso` (`turso` 0.8.4 to 0.9.0-pre) | `kiseri-libsql` (`libsql` 0.10.0, `remote`) |
| --- | --- | --- |
| Embedded file | yes, pure Rust | no (needs `core`, which cannot join `kiseri-sqlite` in a binary) |
| Remote SQL on Turso Cloud | no; the `sync` feature replicates a local file with `push`/`pull` | yes: every statement is an HTTP request to the Cloud database |
| Embedded replica (read local, write delegated) | no; use `turso` `sync` for local-first | only through `libsql` `replication`: C build, clash with `kiseri-sqlite`, and in scratch the replica did not show its own write after `sync()` (below); out of scope for v0.2.0 |
| Database kind on Turso Cloud | Turso Database (new engine) via `sync` | libSQL database (inferred: the docs make a Turso Database with `turso db create --tursodb`, so the plain command makes libSQL) |
| Dialect | SQLite, same compiler | same |

Rule for the docs: "a file or in-memory database in your process: `kiseri-sqlite` or `kiseri-turso`; a Turso Cloud or `sqld` database queried over the network: `kiseri-libsql`; a local file that syncs with Turso Cloud: `kiseri-turso` with its `sync` feature, once it supports it." Embedded replicas of libSQL stay with `libsql` and are not offered.

Embedded replica run, for the record (`libsql` `replication`, `sqld` 0.24.32 and the 0.24.33 image): `sync()` returned `Replicated { frames_synced: 47 }`; a write through the replica went to the primary (`Ok(1)`) and the primary showed it; the replica's next local read still returned the old count, also with `read_your_writes(true)` and after a second `sync()` (`frames_synced: 0`). The docs promise read-your-writes (`docs.turso.tech/features/embedded-replicas/introduction.md`). Cause not found; not pursued.

## Alternatives for the remote crate

`turso_serverless` 0.1.3 (2026-09-04, MIT, same repo as `turso`, by the same maintainer as `libsql`): 4,000 lines, `reqwest` 0.13, tokio `sync` only, no C, it follows `reqwest` for TLS. Speaks `/v3/pipeline` and `/v3/cursor` (`session.rs:240,312`): it ran against the same `sqld` here (execute, query, `last_insert_rowid`, transaction, unique failure as `Error::Constraint(String)`, multi-statement refused with an error, `temp` refused). It reads `extended_code` when the server sends it (`error.rs`, `ProtoError`): `sqld` sends none, Turso Database Cloud may. Docs: `turso_serverless` for Turso Database on Cloud (concurrent writes, `docs.turso.tech/cloud/concurrent-writes.md`). Four releases between 2026-07-26 and 2026-09-04, none since. 148 crates in the normal tree (`reqwest` 0.13, `hyper` 1.13, `rustls` 0.23.49, `rustls-webpki` 0.103.17, `aws-lc-rs`, so a C build through `aws-lc-sys`, which built here in 35 s), a 5.3 MB stripped binary, and `cargo audit` clean (2026-12-18). No `extended_code` from `sqld`, so the same message matching would be needed. Not built into a driver here.

## Gaps against the driver contract

| Contract | Gap |
| --- | --- |
| `Driver::acquire_connection` | the crate has no pool; each `connect()` is a new `hyper` client. A bounded pool with `ConnectionBusy` is the driver's own code, as `kiseri-postgres`'s `pool.rs`; a pooled `Connection` needs `reset()` after idle |
| `QueryResult.insert_id` | only from `execute`; a statement that returns rows has none |
| `stream_query` | native (cursor); one `Rows` at a time per stream; a chunk stream dropped mid-way is a cancel, the connection is discarded |
| `begin_transaction(settings)` | settings ignored (no isolation levels, READONLY not enforced) |
| `commit_transaction` | `TransactionAborted` for `STREAM_EXPIRED`, `TRANSACTION_TIMEOUT`, `invalid baton` |
| `before_query` / `abort_query` | nothing to prepare; abort drops the connection |
| `transaction_ended` | stays false; server-ended transactions show up as errors on the next call |
| Errors | no extended codes; kinds by message |
| Runtime | tokio-only; unlike `kiseri-sqlite` and `kiseri-postgres` (D67), `kiseri-libsql` cannot be runtime-neutral |

## Testing in CI and locally

- Local server without root: `brew install tursodatabase/tap/sqld` (here `sqld 0.24.32`), `sqld -d <dir> --http-listen-addr 127.0.0.1:18080`; or `turso dev --port 8080 [--db-file x.db]` (starts `sqld`, no token needed; `docs.turso.tech/local-development.md`); or Docker `ghcr.io/tursodatabase/libsql-server:latest` (arm64 and amd64, 68 MB, built from `main`). No token is checked unless `--auth-jwt-key-file` is set.
- Isolation per case, which the suite wants (a fresh database for each): `sqld --enable-namespaces --admin-listen-addr ...` (the flag has no environment variable, so a Docker service container cannot set it: the image's command must be overridden, as `compose.yaml` can: `command: ["/bin/sqld", "--enable-namespaces", "--admin-listen-addr", "0.0.0.0:8081"]`), then `POST /v1/namespaces/<name>/create` with `{}` on the admin port, `Builder::namespace(name)` on the client (`x-namespace`, honored only by builds after 2025-06-03, so `latest` but not 0.24.32; the older build resolves a namespace from a `Host` subdomain, `<name>.localhost`), and `DELETE /v1/namespaces/<name>` at the end. Created per case in scratch, 113 cases in 14 s.
- Without namespaces: one database, `--test-threads=1`, drop every table at the start of each case (not tried).
- The repo's gates: add a `test-libsql` recipe beside `test-pg`, a service in `compose.yaml` (the file says "SQLite and Turso are embedded and need no service"), and a CI job with the container started by a step, not a `services:` entry. Not done here.

## Traps

- A `Connection` that ran a `query` fails every call after 10 s idle until `reset()`.
- `query()` returning does not mean the statement ran; a live unread `Rows` blocks its stream.
- A cancelled pipeline call in a transaction poisons the stream.
- The client rewrites SQL (keywords upper-cased, spacing, comments gone, `or replace` as `replace`). Kiseri's compiler output survived in all 113 cases, but a user's `sql::raw` with an unsupported construct fails client-side with a message from the parser, not the server.
- `describe` doubles the round trips of every read: two requests per `select` and per `insert ... returning`; on Cloud (tens of milliseconds) that is the cost, and `libsql` has no public way to skip it.
- No request or connect timeout; a hung server hangs the query.
- `Builder::new_remote` takes the token as a plain `String` stored in the `Database` and sent as `Bearer` on every request; `Debug` of `Database` shows no field (`database.rs:786`). Token rotation needs a new `Database` (`turso_serverless` has `with_auth_token_fn`). Tokens from `turso db tokens create` do not expire unless `--expiration` is set (`docs.turso.tech/cli/db/tokens/create.md`).

## Verdicts

| Item | Verdict | Why |
| --- | --- | --- |
| `libsql` `=0.10.0`, `default-features = false`, feature `remote` | adopt for `kiseri-libsql`, pin exactly | the only way to avoid the C build and the clash; 0.10.0 is the latest release |
| `libsql` `tls` feature | do not forward by default | 8 advisories in its TLS graph; let the user pass a connector, as `kiseri-postgres`'s `tls(connector)` does; offer the feature as an opt-in only until 0.10.1 |
| `libsql` `core`, `replication`, `sync`, `encryption` | reject | C fork clashes with `rusqlite` bundled; Turso steers new local and sync work to `turso` |
| Own pool and own error mapping | adopt | the crate has neither; both are small and tested by the suite |
| `turso_serverless` as the base instead | rejected by the owner (plan-00017 T2, `architecture.md` D75) | no release since 2026-09-04 and a heavier graph; the pick is `libsql` `remote` with the user's connector |
