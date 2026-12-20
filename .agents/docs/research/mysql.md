# MySQL and MariaDB drivers for Kiseri

updated: 2026-12-20

Research behind the v0.3.0 plan (roadmap DR-4 MariaDB, DR-5 MySQL). Versions from the crates.io API on 2026-12-20; sources read from the downloaded `.crate` files of `mysql_async` 0.37.1, `mysql_common` 0.38.2 (and 0.37.3, the one `mysql_async` locks), `mysql` 28.0.4, `sqlx-mysql` 0.9.1, `sqlx-core` 0.9.1, `zero-mysql` 0.8.1, each unpacked in its own directory. Kysely read at commit `5c32a230ee780f3392460da41f6b756d665b27f6` (`src/dialect/mysql/`). Run on aarch64-apple-darwin with Rust 1.100.0, plus an isolated Rust 1.90.0 for the MSRV check, against throwaway Docker servers (MySQL 8.4.13, 9.7; MariaDB 10.11.20, 11.4.14, 11.8.10) that were removed afterwards. Scratch (outside the repo): `scratchpad/{src,probe,probe2,probe3,kysely-mysql,battery.sql,err.sql,out-*.txt}`.

## Answer in one paragraph

One protocol library (`mysql_common`, by one maintainer) sits under `mysql_async` (async, tokio-bound) and `mysql` (sync); SQLx has its own protocol code in `sqlx-mysql`. All three talk to MySQL and MariaDB. `mysql_async` 0.37.1 is the pick: MIT OR Apache-2.0, 2.6M recent downloads, MariaDB-aware (detects MariaDB in the handshake; MariaDB's own connector guide names it and `mysql`), CI against MySQL 9.6/8.4/8.0 and MariaDB 12/11/10, builds on the workspace MSRV 1.90 (checked), no C code with `minimal-rust`. Its costs: it is welded to tokio (a bare executor panics), it is not cancel-safe (a dropped query future leaves the connection desynchronized, so the connection must be thrown away), it cannot take a user TLS connector, and its `rustls-tls` feature pulls `webpki-roots` (CDLA-Permissive-2.0, not in `deny.toml`). The strongest alternative is the sync `mysql` 28.0.4 on a worker thread per connection (kiseri-sqlite's pattern): runtime-neutral, cancel works cleanly, same protocol engine, but one OS thread per connection and no async I/O. `sqlx-mysql` works standalone on smol (run here) but needs `_rt-*` private features, says "Not for direct use", and requires Rust 1.94 (fails the repo's 1.90 gate). The compiler differences between MySQL and MariaDB are real (RETURNING, `create index if not exists`, `on duplicate key update` row alias, JSON operators, lateral, error codes) and the shared migrator SQL does not run on MySQL as written (double-quoted identifiers, `cast(... as text)`).

## 1. Candidates

| | `mysql_async` | `mysql` (sync) | `sqlx-mysql` | `zero-mysql` | others |
| --- | --- | --- | --- | --- | --- |
| Version (date) | 0.37.1 (2026-09-01); 0.37.0 2026-05-25; 0.36.2 2026-03-30 | 28.0.4 (2026-10-16) | 0.9.1 (2026-11-18) | 0.8.1 (2026-12-19) | `diesel` mysql backend needs C `libmysqlclient` (`mysqlclient-sys`); `mysql-connector` 0.0.3 (2024-07, 6 recent downloads); no `mariadb` crate exists |
| License | MIT OR Apache-2.0 | MIT/Apache-2.0 | MIT OR Apache-2.0 | BlueOak-1.0.0 (not in `deny.toml`) | |
| Maintenance | `blackbeam`; repo pushed 2026-12-12, last merge 2026-11-08; 57 open issues and PRs; 420 stars | same maintainer; last push 2026-10-16; 696 stars | `launchbadge/sqlx`; pushed 2026-12-18 (the commit that day fixes "release the migration lock when a migration fails", #4539); 804 open | 1 star, 8 releases in 9 months | |
| Recent downloads | 2.59M | 1.12M | 67.8M (as part of sqlx) | 2.2k | |
| Protocol crate | `mysql_common` ^0.37.1 (locks 0.37.3) | same | own | own | |
| Declared MSRV | none; `cargo +1.90.0 check` passed (`minimal-rust` + `rustls-tls` + `ring`), see section 1.2 | none; `cargo +1.90.0 check` passed | 1.94.0: `cargo +1.90.0 check` fails ("sqlx-core@0.9.1 requires rustc 1.94.0") | none | |
| Runtime | tokio only: `tokio::net::TcpStream::connect` (`src/io/mod.rs:358-364`), `UnixStream` (`src/io/socket.rs:33`), `tokio::fs`, `tokio::spawn` for pool tasks (`src/conn/pool/mod.rs:94,101`) and for the disconnect on drop (`src/conn/mod.rs:77`) | none (blocking sockets) | `sqlx-core` features `_rt-tokio`, `_rt-smol`, `_rt-async-global-executor`, `_rt-async-std` (underscore: private) | | |
| TLS | none by default; features `rustls-tls` (+ `ring` or `aws-lc-rs`), `native-tls-tls`, bundles `default-rustls`, `default-rustls-ring`; its own `SslOpts` (no user connector) | features `native-tls`, `rustls-tls` (aws-lc), `rustls-tls-ring` | `sqlx-core` `_tls-native-tls`, `_tls-rustls-*` | | |
| Prepared statements | binary protocol on `exec*`; text protocol on `query*`; LRU statement cache, default 32 (`DEFAULT_STMT_CACHE_SIZE`, `Opts::stmt_cache_size`, URL `stmt_cache_size`) | same engine; default cache 32 | statement cache in the connection (`persistent`, `connection/executor.rs:124`) | | |
| Affected rows, insert id | `QueryResult::affected_rows()`, `last_insert_id() -> Option<u64>`; `CLIENT_FOUND_ROWS` off by default (`Opts::client_found_rows`) | `affected_rows()`, `last_insert_id()` | `MySqlQueryResult::rows_affected()`, `last_insert_id()` | | |
| Streaming | `QueryResult::next()` row by row, `ResultSetStream` | `QueryResult` is an iterator; dropping it drains the rest (blocking) | `fetch` stream | | |
| Cancellation | none built in; `Conn::id()` + `KILL QUERY <id>` from a second `Conn` works (run); a dropped future leaves the `Conn` desynchronized (run, below) | `connection_id()` + `KILL QUERY` from a second `Conn` works and the connection stays usable (run) | a dropped future leaves the connection usable (run) | | |
| Transactions | `start_transaction(TxOpts)` with `IsolationLevel` (no Snapshot), `with_consistent_snapshot`, `with_readonly`; drop marks `RequiresRollback`, rolled back on the next use (run: `Ginny` row gone) | same shape | `begin()` | | |
| Pool | built-in `Pool` (needs tokio at creation: `tokio::spawn` of the recycler); a bare `Conn` needs no pool | built-in sync `Pool` | `sqlx-core` pool, tied to its runtime | | |
| MariaDB | handshake detection (`maria_db_server_version_parsed`, `conn/mod.rs:533-538`), MariaDB capabilities (`STMT_BULK_OPERATIONS`, `CACHE_METADATA`, `BULK_UNIT_RESULTS`, `opts/mod.rs:1186-1190`), `client_ed25519` and `client_parsec` features; CI matrix MariaDB 10, 11, 12 and MySQL 9.6, 8.4, 8.0 (`azure-pipelines.yml`) | same | CI: MariaDB verylatest, 11.8, 11.4, 10.11, 10.6 and MySQL 8 (`.github/workflows/sqlx.yml` at `v0.9.1`) | | |
| Graph (unique crates, `cargo tree -e normal`) | default 118 (adds C `libz-sys` and `mysql-common-derive`/`syn` 2); `minimal-rust` 102; + `rustls-tls`,`ring` 113; + `rustls-tls`,`aws-lc-rs` 113 (`aws-lc-sys`, C); + `native-tls-tls` 114; + `client_ed25519`,`client_parsec` 116 | `minimal-rust` 87; + `rustls-tls-ring` 100 | 107 with `_rt-smol`, `_tls-none`, `migrate` | | |
| `cargo deny` (repo's allow list, advisories on 2026-12-20) | `minimal-rust`: clean. `rustls-tls`: `webpki-roots` 1.0.12 is CDLA-Permissive-2.0, rejected. `client_ed25519`: RUSTSEC-2026-0620 (`curve25519-dalek` 4.1.3 AVX-512 backend, fix `>=5.1.0` not reachable from `mysql_common` 0.37) | not run (same crates) | clean | | |

### 1.1 MariaDB Rust connector guide

`https://mariadb.com/docs/connectors/other/mariadb-rust-connector-guide` (fetched 2026-12-20): names `mysql` (sync, `mysql = "*"`) and `mysql_async` (tokio; 0.37.0 "includes the MariaDB features"), both from `blackbeam`, plus `mysql_common` as the shared protocol library. MariaDB-specific items it lists: PARSEC authentication (MariaDB 11.6+, automatic, `ed25519` already supported), bulk execution (`COM_STMT_BULK_EXECUTE`, capability `MARIADB_CLIENT_STMT_BULK_OPERATIONS`), metadata skipping (10.6+, `MARIADB_CLIENT_CACHE_METADATA`). No TLS section, no RETURNING mention. There is no separate MariaDB crate.

### 1.2 Runs

All against Docker servers on loopback, `mysql_async` 0.37.1 `minimal-rust` unless noted (`probe/src/main.rs`, `probe/src/bin/*.rs`).

- Auth: root over plain TCP with `caching_sha2_password` (MySQL 8.4.13, 9.7) and `mysql_native_password` (MariaDB 10.11, 11.4, 11.8) connected with no feature. `mysql_native_password` is DISABLED on MySQL 8.4 and the plugin is absent on 9.7 (`information_schema.plugins`).
- TLS: `rustls-tls` + `ring` with `with_danger_accept_invalid_certs(true)` and skipped domain validation connected to MySQL 8.4, 9.7, MariaDB 11.4, 11.8 over TLSv1.3 (`show session status like 'Ssl_version'`).
- Binary protocol: `exec_iter` insert of two rows: `affected_rows()` 2, `last_insert_id()` `Some(1)`. An update that sets a column to its current value: `affected_rows()` 0 on both servers (matched 1, changed 0): `CLIENT_FOUND_ROWS` is off. mysql2, which Kysely uses, turns `FOUND_ROWS` on in its default flags (`lib/connection_config.js` on `master`, checked 2026-12-20).
- Text protocol returns every value as `Bytes` (`"1"`, `"2.5"`); the binary protocol returns `Int(1)` and `Bytes("2.5")` (decimal stays text). JSON: MySQL reports `MYSQL_TYPE_JSON`; MariaDB reports `MYSQL_TYPE_BLOB` with charset 224 (a `longtext` with `CHECK (json_valid(...))`; MariaDB keeps the text as written, MySQL normalizes `{"a":[1,2]}` to `{"a": [1, 2]}`).
- Prepared protocol on statements with no parameters (`probe/src/bin/prep.rs`): MySQL 8.4 refuses `start transaction`, `begin`, `savepoint`, `rollback to savepoint`, `release savepoint`, `lock tables` with error 1295 ("not supported in the prepared statement protocol yet"); MariaDB 11.4 accepts them. Both accept DDL, `commit`, `rollback`, `set transaction`, `select get_lock(...)`. Transaction control therefore has to go through the text protocol (`query_drop`).
- Multi-statement: both `mysql_async` and `sqlx-mysql` always set `CLIENT_MULTI_STATEMENTS` (`opts/mod.rs:1158`, `sqlx-mysql/src/connection/stream.rs:48`); a prepared statement rejects `select 1; select 2` with 1064, the text protocol would run both.
- Streaming: 5,000 rows through `QueryResult::next()`.
- DDL in a transaction: `begin; insert; create table; rollback` leaves the insert in place on both servers (implicit commit). Same through the driver (`tx.rollback()` after DDL, row still there).
- A dropped `Transaction` (no commit or rollback) is rolled back before the next statement (row absent).
- Cancel with `KILL QUERY <Conn::id()>` from a second connection: `select sleep(10)` ends after 304 ms; MySQL 8.4 returns `Ok` (a killed `sleep()` returns 1, no error), MariaDB 11.4 returns error 1317 (70100). The connection works afterwards.
- A dropped future (`tokio::time::timeout(200ms, conn.query_drop("select sleep(2)"))`, then `conn.query_first("select 2")` on the same `Conn`) returns `Some(0)` after 2.0 s: the answer to `sleep(2)` was read as the answer to `select 2`, and the next statement reads one answer behind. Both servers. Upstream says the same: "All existing Routines are expected to be cancel-safe. This means that if the future is dropped mid-routine, the connection will be left in a broken state (from the pool's perspective)" (blackbeam, `mysql_async` issue 401, 2026-07-03); the routine sets `inner.disconnected = true` while it runs. With `sqlx-mysql` on smol the same drop leaves the connection usable: `select 2` returned 2 (`probe2/src/bin/cancel.rs`). With the sync `mysql`, `KILL QUERY` from another thread ends the blocked call and the connection answers the next statement (`probe3`).
- No bare executor: `futures_executor::block_on(Conn::new(..))` panics at `tokio-1.54.2/src/net/tcp/stream.rs:167` ("there is no reactor running"). The same future polled by `futures_executor::block_on` through a wrapper that calls `Runtime::enter()` on every poll of a private multi-thread tokio runtime works (`probe/src/bin/rt.rs`, MySQL 9.7, MariaDB 10.11, 11.8). The runtime needs `enable_all` (reactor and timer) and the guard on every poll, including the poll that drops a `Conn` (its drop spawns the disconnect through `Handle::try_current()`).
- `Conn::reset()` (`COM_RESET_CONNECTION`) on MySQL 8.4, 9.7 and MariaDB 11.4: releases a `GET_LOCK` lock (another connection then takes it), drops session variables, drops a temporary table, ends an open transaction. A pool `recycle` that resets cannot return a connection that still holds the migration lock.
- `sqlx-mysql` 0.9.1 standalone on `futures_executor::block_on` with `sqlx-core` features `_rt-smol`, `_tls-none`: connect, bind, `fetch_one`, `execute` (`rows_affected` 2, `last_insert_id` 1) on MySQL 8.4 and MariaDB 11.4 with `ssl-mode=disabled` (`probe2`). It compiles only with `rust-version >= 1.94`.

## 2. MariaDB and MySQL differences a compiler or driver meets

Battery `scratchpad/battery.sql` and `err.sql`, run on MySQL 8.4.13 and 9.7, MariaDB 10.11.20, 11.4.14, 11.8.10. MySQL 8.4 and 9.7 gave the same results as each other; the three MariaDB versions gave the same results as each other (`out-*.txt`).

| Item | MySQL 8.4 / 9.7 | MariaDB 10.11 / 11.4 / 11.8 | Kysely |
| --- | --- | --- | --- |
| `returning` | syntax error 1064 on insert, delete, update, replace | works on insert, delete, replace; update is a syntax error | `supportsReturning = false` for `MysqlAdapter` (`mysql-adapter.ts:12`); MariaDB has no dialect of its own |
| `create index if not exists`, `drop index if exists`, `alter table ... drop column if exists` | all syntax errors | all work | `MysqlQueryCompiler.visitCreateIndex` writes `if not exists` unconditionally (`mysql-query-compiler.ts:80-83`), which MySQL itself rejects |
| `insert ... on duplicate key update x = values(c)` | works | works | `onDuplicateKeyUpdate` (MySQL only); Kiseri has none (no `duplicate key` in `crates/kiseri/src`) |
| `insert ... as new on duplicate key update x = new.c` (row alias) | works | syntax error | |
| `->`, `->>`, `cast(... as json)` | work, native `json` type | syntax errors; `json` is `longtext` + `check (json_valid())` | |
| `lateral` | works | syntax error | |
| CTE (recursive), window functions, `intersect`/`except`, `skip locked`, `rename column`, `check` | work | work (10.11 included) | |
| Identifier quote | backtick; `ANSI_QUOTES` is a session `sql_mode` flag, off by default | same | `getLeftIdentifierWrapper` backtick, doubles it (`mysql-query-compiler.ts:34-46`) |
| String escape | backslash escapes unless `NO_BACKSLASH_ESCAPES` | same | `sanitizeStringLiteral` doubles `\` and `'` (`:50-54`) |
| Placeholder | `?` | `?` | `?` |
| Transactional DDL | none: implicit commit | none (atomic DDL is crash safety, still commits implicitly; run on 11.4) | `supportsTransactionalDdl = false` (`:8`) |
| Migration lock | `GET_LOCK(name, timeout)`; several locks per session; name over 64 chars is error 4163 | same function; a 65-character name was accepted on 10.11 to 11.8 | `select get_lock('ea586330-2c93-47c8-908d-981d9d270f9d', 3600)` and `release_lock` (`mysql-adapter.ts:5-6,17-33`); lock freed when the session ends (run: after `disconnect` another session got it) |
| Transaction start | `set transaction isolation level X, read only` then `begin`; `snapshot` is a syntax error; `start transaction read only` works | same | `set transaction ...` then `begin` (`mysql-driver.ts:134-150`) |
| Default auth plugin | `caching_sha2_password`; `mysql_native_password` disabled on 8.4 (SQLx's CI starts `mysqld --mysql-native-password=ON`), gone on 9.x | `mysql_native_password`; `ed25519` loadable; `parsec` from 11.4.1 (mysql_async tests `client_parsec` for `>= 11.4.1`, `client_ed25519` for `>= 11.6.2`) | |
| Default collation | `utf8mb4_0900_ai_ci` | `utf8mb4_uca1400_ai_ci` (11.4) | |
| Default `sql_mode` | `ONLY_FULL_GROUP_BY,STRICT_TRANS_TABLES,NO_ZERO_IN_DATE,NO_ZERO_DATE,ERROR_FOR_DIVISION_BY_ZERO,NO_ENGINE_SUBSTITUTION` | `STRICT_TRANS_TABLES,ERROR_FOR_DIVISION_BY_ZERO,NO_AUTO_CREATE_USER,NO_ENGINE_SUBSTITUTION` | |
| Error numbers | unique 1062 (23000), key text `house.uq_house_name`; not null 1048; foreign key 1452 / 1451; check 3819 (HY000); missing table 1146 (42S02); missing column 1054 (42S22) | same except: key text `uq_house_name` (no table prefix); check 4025 (23000) | |
| Affected rows | changed rows, or matched rows with `CLIENT_FOUND_ROWS` | same | mysql2 sets `FOUND_ROWS`; `QueryResult.numChangedRows` carries `changedRows` (`mysql-driver.ts:198-205`); Kiseri omits it (K13) |
| Version string | `8.4.13`, comment `MySQL Community Server - GPL` | `11.4.14-MariaDB-ubu2404`, comment `mariadb.org binary distribution`; `Conn::server_version()` returns the numeric triple and the MariaDB flag is private (`ConnInner::is_mariadb`), so a driver reads `select version()` itself | |

Supported windows (endoflife.date, 2026-12-20): MySQL 9.7 LTS (2026-04-21, EOL 2034-04-30), 8.4 LTS (2024-04-30, EOL 2032-04-30), 8.0 EOL 2026-04-30; MariaDB 12.3 LTS (EOL 2029-06-12), 11.8 LTS (2028-06-04), 11.4 LTS (2029-05-29), 10.11 LTS (2028-02-16), 10.6 EOL 2026-07-06. MariaDB `returning` exists from 10.5 by MariaDB's own history (not run: the oldest server run is 10.11).

## 3. What the repo needs from MySQL

- The migrator SQL is written for Postgres and SQLite: `select "name", "version", "batch", "checksum", cast("executed_at" as text) as "executed_at" from ...` (`crates/kiseri/src/migration/migrator.rs:326-327`), `insert into ... ("name", "version", ...)` (`:574`), `delete from ... where "name" =` (`:596`). On MySQL `"name"` is a string literal unless `ANSI_QUOTES` is set, and `cast(... as text)` is a syntax error (`cast(... as char)`). The table is made through the schema builder with `varchar(255)`, `bigint`, `integer`, `varchar(64)`, `timestamp` (`:308-315`), which MySQL accepts.
- `Migrator::run_step` opens a transaction only when `adapter.supports_transactional_ddl()` (`migrator.rs:480,533`), so MySQL and MariaDB run each migration without one and a half-run migration leaves its changes and no row (SQLx records the row first with `success = false`, section 4).
- `DatabaseConnection::begin_transaction` must send `set transaction ...` and `begin` through the text protocol (`mysql_async` `query_drop`) because MySQL's prepared protocol refuses them (section 1.2).
- `DialectAdapter` flags are sync and read at compile time; flavor detection is async at connect, so either the user states the flavor or the dialect reads the version before compiling.
- `kiseri-conformance::Profile` (`harness.rs:13-61`) fields for MySQL: `reports_insert_id: true`, `native_value_types: false` (JSON and dates come back as bytes or text through the binary protocol; JSON is `longtext` on MariaDB), `unique_violation_code: Some("1062")` (or SQLSTATE `23000`; the choice is the owner's), `primary_key_violation_code` 1062, `missing_table_code` 1146 or `42S02`, `single_connection: false`, `transaction_settings: true`, `aborts_after_error: false`, `temp_tables: true`, `ignore_query_finishes: true`, `migration_lock: true`; `endless_number` and `slow_number` must be a heavy join or `sleep()` text (a killed `sleep()` ends without an error on MySQL, so a case that expects an error needs a table scan).
- Both crate names are reserved on crates.io as `0.0.0` placeholders by the repository owner (created 2026-12-16: `kiseri-mysql` "planned for v0.3.0", `kiseri-mariadb`).
- `crates/AGENTS.md` says "A driver crate never depends on another driver crate's driver"; `kiseri-turso` and `kiseri-libsql` reach the SQLite compiler through `kiseri-sqlite` with `default-features = false`. A `kiseri-mariadb` that wants the MySQL driver and not only its dialect would need that rule changed.

## 4. How SQLx handles MySQL migrations (`sqlx-mysql` 0.9.1 `src/migrate.rs`)

- Table `_sqlx_migrations(version BIGINT PRIMARY KEY, description TEXT, installed_on TIMESTAMP, success BOOLEAN, checksum BLOB, execution_time BIGINT)` (`:104-114`).
- Lock: `SELECT GET_LOCK(?, -1)` (wait forever) with the id `format!("{:x}", 0x3d32ad9e * crc32(database_name))` (`:342-349`); unlock `RELEASE_LOCK`. Taken and released on the migrator's connection. The 2026-12-18 commit "release the migration lock when a migration fails (#4539)" shows the failure path was wrong until days ago.
- `apply`: opens a transaction, inserts the row with `success = FALSE` and `execution_time = -1`, runs the SQL, updates `success = TRUE`, commits, then updates `execution_time` (`:190-260`). The comment says it "cannot really isolate migrations due to implicit commits caused by table modification" and records the row first "to somewhat try to detect this": a failed DDL leaves a `success = FALSE` row, and the next run refuses (`dirty_version`).
- CI (`.github/workflows/sqlx.yml`, `tests/docker-compose.yml` at `v0.9.1`): `mysql:8` with `mysqld --mysql-native-password=ON`; `mariadb:verylatest`, `11.8`, `11.4`, `10.11`, `10.6`; each against runtimes `async-global-executor`, `smol`, `tokio` and TLS `native-tls`, `rustls-aws-lc-rs`, `rustls-ring`, `none`; started with `docker compose run -d`, not service containers; wait with `mysqladmin ping` or `mariadb-admin ping`.

## 5. CI and local recipes

Run here (Docker 27.5.1): `mysql:8.4` (8.4.13), `mysql:9.7`, `mariadb:11.4`, `11.8`, `10.11`; environment `MYSQL_ROOT_PASSWORD`, `MYSQL_DATABASE` (MySQL image) and `MARIADB_ROOT_PASSWORD`, `MARIADB_DATABASE` (MariaDB image) create root and the database on first start. Health: `mysqladmin ping -h 127.0.0.1 -uroot -p<pw>` ("mysqld is alive", rc 0) on the MySQL image; `healthcheck.sh --connect --innodb_initialized` (shipped in the MariaDB image, rc 0) on the MariaDB image. First start took under 40 s here. `.github/workflows/ci-rust.yml` already has a `postgres` job with `services:`, a `strategy.matrix`, and a separate MSRV job that runs `cargo +1.90.0 check --workspace --all-features --all-targets --locked`; a MySQL and a MariaDB job copy that shape. `compose.yaml` has `pgsql` and `libsql` services bound to `127.0.0.1` with throwaway credentials, and `justfile` has `test-pg` (needs `DATABASE_URL`, runs `-- --include-ignored`). Analogues: compose services `mysql` and `mariadb` on loopback ports, `just test-mysql` and `just test-mariadb` with a `DATABASE_URL`-style variable each.

## 6. Verdicts

| Item | Verdict | Why |
| --- | --- | --- |
| `mysql_async` 0.37.1, `default-features = false`, `minimal-rust` | recommended | maintained, MariaDB-aware, 1.90 passes, 102 crates, no C, deny clean |
| `mysql_async` TLS | open | `rustls-tls` + `ring` works on 4 servers but needs `CDLA-Permissive-2.0` in `deny.toml`; `native-tls-tls` brings OpenSSL on Linux; no user connector as `kiseri-postgres` takes |
| `mysql_async` built-in `Pool` | reject | `tokio::spawn` at creation; a `deadpool` core manager as in `kiseri-postgres` fits the `Driver` model and its `recycle` can call `Conn::reset()` |
| `mysql_async` `client_ed25519` / `client_parsec` | owner | RUSTSEC-2026-0620 on `curve25519-dalek` 4.1.3 (ed25519) needs an ignore |
| sync `mysql` 28.0.4 on worker threads | runner-up | runtime-neutral, cancel by `KILL QUERY` leaves the connection usable, 87 crates; one thread per connection |
| `sqlx-mysql` standalone | reject | private `_rt-*` features, "Not for direct use", Rust 1.94 > 1.90 |
| `zero-mysql` | reject | BlueOak-1.0.0, 1 star |
| `diesel` + `libmysqlclient` | reject | C client library |
