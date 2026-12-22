# MSSQL driver: which crate to build on (DR-6)

Researched 2026-12-22 for roadmap item DR-6 (`.agents/docs/roadmap/roadmap-00002-database-drivers.md:113-120`, parked, target v0.7.0). Read-only for the repo. Probes ran against SQL Server 2022 (RTM-CU28-GDR 16.0.4335.5, Developer) in the container `kiseri-research-mssql` on 127.0.0.1:14330, under Rosetta on Apple silicon. The researcher's scratch probes (`out/`, `src/`, `data/` below) were not kept in the repo; their results are quoted here.

## Answer in one paragraph

Build `kiseri-mssql` on **tiberius 0.13.0** (`default-features = false`, features `rustls` + `tds80`), with its own deadpool-core 0.13 manager, a tokio task per statement (the `kiseri-mysql` `Held` pattern), and cancellation by `KILL <spid>` from a control connection. Tiberius is the only maintained pure-Rust TDS client with a real record: 6.75M downloads, MSRV 1.88 (below the repo's 1.90), MIT/Apache-2.0, passes the repo's `deny.toml`, and it is what Prisma's quaint runs in production. Every behaviour Kiseri needs worked in the probes (placeholders `@P1`, `OUTPUT`, multi result sets, isolation levels 1 to 5 including Snapshot, `sp_getapplock` migration lock, error numbers, streaming), with three traps: tiberius's own `cancel_query` is broken after a dropped future (upstream #459), its `save_transaction` request is rejected by the server (so savepoints go through T-SQL), and `rustls` pulls `aws-lc-sys` (C) with no way out, which contradicts the current "never aws-lc-rs" rule in `crates/AGENTS.md`. Runner-up is Microsoft's `mssql-tds` 0.5.0 (native attention cancel that keeps the connection, but tokio `full` hard-wired, OpenSSL on Linux, pre-1.0 churn, no declared MSRV). `mssql-rs` is ruled out by MSRV 1.95. SQLx has no MSSQL driver since 0.7 (removed 2023-06-30) and the owner's discussion link is about that removal, not about tiberius.

## 1. The owner's references

| Reference | What it says | Evidence |
|---|---|---|
| SQLx discussion #1616 | "Update: Our Plans Regarding MSSQL and Other Proprietary Drivers" (abonander, 2022-01-07): keep it under AGPL with a commercial exemption. 2022-09-23: the driver "doesn't support TLS or any MSSQL-specific features", a rewrite is planned. 2024-09-29: plans "on indefinite hold"; sqlx-oldapi named as an unaffiliated fork. 2026-07-16 lovasoa announces sqlx-sqlserver; 2026-09-10 sqlx-mssql-odbc; 2026-12-12 sqlx-odbc. Tiberius is not mentioned. | `data/disc1616.json` (GraphQL dump of <https://github.com/transact-rs/sqlx/discussions/1616>, checked 2026-12-22) |
| SQLx 0.7.0 | "The MSSQL driver has been removed as it was not nearly at the same maturity level... return as part of our planned SQLx Pro offering". | `data/sqlx-changelog.md` lines 1403 and 1424 (0.7.0, 2023-06-30) |
| tiberius | Pure-Rust TDS client, repo `tiberius-rs/tiberius` (`prisma/tiberius` redirects here). 0.13.0 on 2026-09-25 after 0.12.3 (2024-07-19). 456 stars, 65 open issues, last commit 2026-09-25, newest issue 2026-12-13, new volunteer maintainers (issue #427). | crates.io API and GitHub, 2026-12-22 |
| microsoft/mssql-rs | Microsoft SQL Server drivers team. Two crates: `mssql-tds` (protocol, 0.5.0) and `mssql-rs` (tiberius-style facade, 0.5.0). "Not currently accepting external pull requests"; issues-only support. First release 2026-09-10 (tds) and 2026-11-10 (rs alpha), 0.5.0 on 2026-11-25. | `src/mssql-rs-0.5.0/`, `src/mssql-tds-0.5.0/` READMEs, crates.io |

## 2. Candidates

Dependency counts are unique crates excluding the root, from `cargo tree -e normal` (macOS / Linux / Windows targets). Deny ran against a copy of the repo `deny.toml` with advisories fetched 2026-12-22 (`out/deny-*.txt`); MSRV from `cargo +1.90.0 check` (`out/msrv-summary.txt`). The repo MSRV is 1.90.

| Candidate | Version, date | License | Declared MSRV | Deps (mac / linux / win) | 1.90 check | cargo deny | Runtime | TLS | Verdict |
|---|---|---|---|---|---|---|---|---|---|
| tiberius, default features | 0.13.0, 2026-09-25 | MIT/Apache-2.0 | 1.88 (`Cargo.toml:14`) | 84 / 82 / 86 | pass | ok | neutral | native-tls (OpenSSL on Linux) | not recommended: C OpenSSL |
| tiberius `rustls` + `tds80` | same | same | 1.88 | 58 / 55 / 54 | pass | ok | neutral | rustls with aws-lc-rs (C, unavoidable) | recommended |
| mssql-tds | 0.5.0, 2026-11-25 | MIT | none (edition 2024, let-chains) | 93 / 90 / 99 | pass | ok | tokio `full` | OpenSSL on Linux, Network.framework on macOS, SChannel on Windows | runner-up |
| mssql-rs | 0.5.0, 2026-11-25 | MIT | 1.95 (`Cargo.toml:14`) | 108 / 105 / 113 | FAIL ("requires rustc 1.95") | ok | tokio | as mssql-tds | out unless MSRV moves |
| sqlx-oldapi (mssql, runtime-tokio-rustls) | 0.6.60, 2026-11-25 | MIT OR Apache-2.0 | n/a | 110 / 111 / 114 | pass | ok | tokio | rustls | rejected |
| sqlx-sqlserver | 0.0.6, 2026-11-20 | not recorded | 1.94 | not counted | FAIL (sqlx-core 0.9.1 needs 1.94) | ok | tokio | native-tls | rejected (559 downloads) |
| odbc-api | 30.1.0, 2026-11-10 | MIT | n/a | 12 / 12 / 25 | pass | ok | sync | driver's own | rejected |
| mssql-client | 0.20.2, 2026-07-07 | MIT OR Apache-2.0 | 1.88 | 68 / 69 / 71 | pass | ok | tokio | rustls (ring and aws-lc-rs both in tree) | watch, not probed |
| bb8-tiberius | 0.17.0, 2026-11-20 | MIT | n/a | 55 / 56 / 58 | scratch artifact only (a fresh lock resolved tokio 1.55 with parking_lot 0.13, which needs 1.95; the repo locks tokio 1.54.2 and parking_lot 0.12.5) | ok | tokio | follows tiberius | pool: does not fit house style |
| deadpool-tiberius | 0.1.10 | not recorded | n/a | 93 / 91 / 98 | pass | ok | tokio | tiberius `>=0.12,<0.14` | pool: deadpool 0.12, repo is on 0.13 |

Notes.

- aws-lc-sys's license expression (`ISC AND (Apache-2.0 OR ISC) AND Apache-2.0 AND MIT AND BSD-3-Clause AND ...`) passes the repo allow list (`deny.toml`: MIT, Apache-2.0, Apache-2.0 WITH LLVM-exception, Unicode-3.0, BSD-2/3, ISC, Zlib, CDLA-Permissive-2.0).
- tiberius `rustls` always needs aws-lc-rs: `src/client/tls_stream/rustls_tls_stream.rs:24,171-175,271-286` falls back to `aws_lc_rs::default_provider()` unless the process installed a default provider. The `rustls-webpki-roots` feature adds only `webpki-roots` (CDLA license, already allowed).
- tiberius `tds80` requires a TLS feature (`src/lib.rs:204-211`).
- `odbc-api` needs unixODBC/iODBC plus a proprietary Microsoft driver, and async covers only one-shot queries (its README lines 32-62, 89-92). That breaks the single-binary CLI story.
- sqlx-oldapi: own TDS code forked from sqlx 0.6; `MssqlDatabaseError` exposes only `message()`, so no error number is reachable; defaults are `encrypt: On` and `trust_server_certificate: true` (`options/mod.rs:78-79`), meaning it accepts any certificate. It drags a whole sqlx 0.6 tree that duplicates Kiseri's own layers.
- Diesel has no official MSSQL backend. sea-query's MSSQL support is in the closed commercial SeaORM X. Quaint (Prisma) is not published (crates.io 0.2.0-alpha.13 is from 2020); it is a tiberius client.

### Details of the two finalists

tiberius 0.13.0 (`src/tds.rs`, `src/client/*`, `CHANGELOG.md`):

- `EncryptionLevel` {Off, On, NotSupported, Required, Strict} (`src/tds.rs:19-31`); default Required with a TLS feature, NotSupported without (`src/client/config.rs:242,248`).
- 0.13.0 changelog: encrypt default Required, `command_timeout` 30 s and `handshake_timeout` 15 s defaults, sspi-rs NTLM, client certificates, `Command`/RPC API, secrecy credentials.
- Auth: SQL login, Windows (winauth on Windows, sspi-rs NTLM on Unix), Integrated (GSSAPI), Azure AD token (`src/client/auth.rs:67-92`).
- ADO and JDBC string parsers: `Config::from_ado_string` (`config.rs:893`), `from_jdbc_string` (`:918`).
- Errors: `Error::Server(TokenError)` with `code()` and `is_deadlock()` (`src/error.rs`).
- Cancellation-safety doc: `src/client.rs:65-81`. Parameters are hard-coded `@P{n}` (`src/client.rs:857`).
- Savepoint request encodes the name through `encode_b_varchar` (UTF-16 char count), which the server rejects (`src/tds/codec/transaction_manager.rs:155-157`).

mssql-tds 0.5.0 (`src/mssql-tds-0.5.0/`):

- Strict (TDS 8) is the default (README; `docs/connection-behavior.md:7-11`).
- Native cancellation: `CancelHandle` (`src/core.rs:27-80`), `ExecuteOptions{cancel}` (`src/connection/tds_client.rs:10343`), `cancel_query(timeout_secs)` (`:9600`), `abandon_query` (`:9628`).
- Transactions: `begin_transaction(isolation, name)` (`:9868`), `save_transaction` (`:9910`), `rollback_transaction(name, ..)` (`:9976`).
- Auth: password, SSPI/GSSAPI, many Entra flows (`client_context.rs:170+`).
- Cargo: edition 2024, no `rust-version`, `tokio` with `features=["full"]`, `native-tls` + `tokio-native-tls`, `openssl` on non-Windows non-macOS, `x509-parser`; defaults `integrated-auth`, `tls-network-framework-on-macos`, `tls-schannel-direct-on-windows`.
- Five releases in 11 weeks (0.1.0 2026-09-10 to 0.5.0 2026-11-25); 216k downloads.

## 3. Probes against SQL Server 2022

### 3.1 Server and container

- Start to "ready for client connections" took about 14 s with the image pulled (first pull 24 s). RSS about 0.77 to 1.07 GiB with `MSSQL_MEMORY_LIMIT_MB=1536` and no cgroup limit. The Docker VM has 5.86 GiB total.
- `docker manifest inspect`: the 2019, 2022 and 2025 images are amd64 only. Local sizes 412 MB, 485 MB, 478 MB. `azure-sql-edge` lists arm64 but retired 2025-09-30 and has no arm64 update after 1.0.7 (web search). Apple-silicon development therefore needs Rosetta amd64 emulation.
- The image has `wget` and `python3` and no `curl`. `sqlcmd` is only at `/opt/mssql-tools18/bin/sqlcmd`; the old `/opt/mssql-tools/bin` path is gone (mssql-docker issue #898, 2024-09-17; for the 2025 image this rests on a web search, not a run).
- Healthcheck verified inside the container: sqlcmd with `-C`, `-Q "select 1"`, `-b` and `-o /dev/null` against localhost as `sa` returned rc 0 in 0.185 s; a wrong password returned rc 1; omitting `-C` returned rc 1.
- Password policy: `kiseri` is rejected ("too short, at least 8 characters"); a policy-compliant value is accepted. The house `kiseri`/`kiseri` credentials cannot be used for SA.

### 3.2 tiberius (`out/probe-tib-b1.txt` to `b9`)

Placeholders and SQL shape

- `@P1` works (hard-coded by tiberius). `@p1` works. `@1` fails with error 137. `?` fails with 102. (`select $1` is a money literal, not a placeholder.)
- `OUTPUT inserted.id, inserted.name` works for multi-row insert; `OUTPUT deleted/inserted` works for update and delete.
- `insert; select scope_identity()` returns a decimal as a result set.
- Execute counts are per statement (`[3]`, `[3,1]`). `set nocount on` inside the RPC gives `[]` and does not stick across calls (sp_executesql scope). Multiple result sets (`[1,1,0]`) work.
- Parameter cap: 2098 user parameters OK, 2100 fails with 8003. `values` row cap: 1001 rows fails with 10738.
- `@@options` = 5432 (QUOTED_IDENTIFIER on, ANSI_NULLS on, ARITHABORT off, XACT_ABORT off); double-quoted identifiers work.

Error numbers

- 2627 unique constraint and PK, 2601 unique index, 547 FK and check (same number), 515 not null, 208 missing table, 207 missing column, 8134 divide by zero, 18456 login failed, 4060 missing database, 596 killed session. 1205 deadlock comes from Quaint's table and tiberius's `is_deadlock()`, not reproduced.
- The server message for a duplicate carries the value ("The duplicate key value is (Gryffindor)"). The `crates/AGENTS.md` rule that an error text never carries a duplicate entry's value means the driver must rewrite the message.

Transactions

- TM begin works with isolation 1 to 5 (checked with `sys.dm_exec_sessions.transaction_isolation_level`), Snapshot included on a database with `ALLOW_SNAPSHOT_ISOLATION ON`.
- tiberius `save_transaction` fails with error 3976 ("transaction name has the odd length") or 3979, and the failed TM request kills the open transaction (trancount 0). T-SQL `save transaction sp1` and `rollback transaction sp1` work and keep the earlier insert. `release savepoint` is a syntax error (102): release is a no-op.
- A failed statement with XACT_ABORT off leaves the transaction open (trancount 1). With XACT_ABORT on the server ends it, and a following TM rollback returns 3903.
- Isolation persists on the session after commit, and `begin_transaction()` with Unspecified keeps the previous level. A pooled connection must always get an explicit level (Quaint does the same: `requires_isolation_first: true`, `native/mod.rs:32-51`).
- DDL inside a transaction rolls back (`object_id` is NULL afterwards).

Types

- bit to `bool`, datetime2 to `NaiveDateTime`, datetimeoffset to `DateTime<FixedOffset>`, uniqueidentifier to `Uuid`, decimal to `Numeric`, money to `F64`, varchar and nvarchar to `String`, varbinary to `Binary`. JSON is `nvarchar(max)`; `for json path` and `json_value` work. The 2025 native `json` type was not tested.

Streaming and cancel

- 5000 rows via `into_row_stream` fine. Dropping the stream with rows pending leaves the connection usable (tiberius drains).
- A dropped future mid `waitfor`, then the next query: succeeds only after waiting out the drain (2.7 s). No cancellation.
- `cancel_query` after a dropped future is broken: error "Never got a DONE token acknowledging the Attention signal", then the next query returns a stale result (`out/v1-trace.txt`: DONE_ERROR then DONE_ATTN in two messages; `flush_done_attention` stops at the first end-of-message, `src/tds/stream/token.rs:221-241`). Matches open upstream issues tiberius-rs/tiberius#459 (2026-10-13) and #79. `cancel_query` on an idle connection returns OK.
- `command_timeout(1s)` returns `Io TimedOut`, after which the client refuses further use ("left out of sync").
- A dropped future while sending a 40 MB parameter poisons the connection ("cancelled write"); later use fails cleanly.
- `KILL <spid>` from a second connection (after 300 ms) ends the query with error 596 (class 21), then the connection is BrokenPipe/EOF. SQL Server has no `KILL QUERY`.

TLS (rustls build)

- Required, and On with `trust_cert`: `encrypt_option` TRUE. Off: FALSE (login-only encryption). NotSupported: FALSE.
- Required without `trust_cert` fails: rustls reports `UnsupportedCertVersion` for SQL Server's auto-generated X.509 v1 self-signed certificate. Dev and CI need `trust_cert()` or a real certificate.
- Strict against a non-strict server fails with `UnexpectedEof "tls handshake eof"`. TDS 8 against a real strict server needs SQL Server 2025 (`mssql-conf network.forcestrict 1`) and a CA-signed certificate (web search of the Microsoft docs); not tested.
- ADO (`server=tcp:127.0.0.1,14330;User ID=..;Password=..;Database=..;Encrypt=true;TrustServerCertificate=true`) and JDBC (`jdbc:sqlserver://host:port;user=..;password=..;databaseName=..;encrypt=true;trustServerCertificate=true`) strings work; an ADO string with no `Encrypt` key ends up encrypted.

Runtime neutrality

- With `rustls`, tiberius ran on `smol::block_on` and on `futures_executor::block_on` over smol's `TcpStream`, TLS encrypted (bin `s1_smol`). No tokio needed by tiberius itself.

Migration lock (`sp_getapplock`)

- Call shape: declare an int, `exec @r = sp_getapplock @DbPrincipal='dbo', @Resource='kiseri_migrations', @LockMode='Exclusive', @LockOwner='Session', @LockTimeout=N`, then `select @r`.
- Holder: 0. A second session with timeout 0: -1; with 500 ms: -1 after 507 ms. Re-acquiring on the same session: 0 (reentrant with a count, two releases needed). Survives commit and rollback. Freed when the holder's connection drops. Works inside a transaction with `@LockOwner='Session'`.

### 3.3 mssql-rs / mssql-tds (`out/probe-msrs-m*.txt`, Rust 1.100)

- Works against 2022 over macOS Network.framework TLS (Required with trust).
- `@P1` parameters, `OUTPUT`, execute counts, `nocount` behave as with tiberius. Errors arrive as `SqlServerError{diagnostics}`.
- Native `begin_transaction(Snapshot)`, `save_transaction("sp1")` and `rollback_transaction(Some("sp1"), None)` work (unlike tiberius).
- mssql-rs: a dropped future marks the client dead; the next operation fails at once with "Connection is known dead" (`src/client.rs:28-60`).
- Native cancel through `CancelHandle` + `ExecuteOptions{cancel}` from another task works: a `waitfor` was cancelled at about 315 ms, then `close_query` OK, then the next query OK. Heavy row streaming: execute returns Ok, `close_query` returns the cancelled error, the next query is OK. Native drop then `cancel_query(5)`: OK in 301 ms. Cancel inside a transaction keeps trancount 1.
- TLS: Required/On is encrypted; Off/NotSupported is not; Required without trust fails ("validity period in the certificate exceeds the maximum allowed"); Strict against a non-strict server fails (OSStatus -9816).
- The Linux (OpenSSL) path of mssql-tds was not run (only macOS available).

## 4. How peers handle MSSQL

| Topic | Kysely (tedious + tarn, commit 5c32a230) | SQLx 0.6.3 (removed in 0.7) | sqlx-oldapi 0.6.60 | Quaint (prisma-engines d1b3f377) | SeaORM X / sea-query | Diesel |
|---|---|---|---|---|---|---|
| Engine | tedious | own TDS, about 4.2k lines | same, TLS added | tiberius | closed "SQLz" driver | no backend (third-party `diesel-mssql`) |
| Placeholder | `@1` (`mssql-query-compiler.ts:12-14`) | `@p{n}` (`arguments.rs:69-72`) | `@p1` | tiberius `@P{n}` | not public | n/a |
| Returning | `OUTPUT` (`mssql-adapter.ts:7-53`, `supportsOutput`) | none | none | `OUTPUT INSERTED` | `RETURNING` becomes `OUTPUT INSERTED/DELETED` | n/a |
| Insert id | none, `numAffectedRows` only (`mssql-driver.ts:212-235`) | not confirmed in the source read | same | via `OUTPUT` | `OUTPUT` | n/a |
| Transactions | tedious begin with isolation (`mssql-driver.ts:128-143,287-308`) | `BEGIN TRAN` (`transaction.rs:22-25`) | same | `BEGIN TRAN`, `SET TRANSACTION ISOLATION LEVEL` first | `BEGIN TRAN` | n/a |
| Savepoint | `saveTransaction(name)`, `rollbackTransaction(name)` (`:237-253`) | `SAVE TRAN _sqlx_savepoint_{n}`; commit is a no-op (`transaction.rs:40-42,57-60`) | same | n/a | `SAVE TRAN _sqlz_savepoint_n` | n/a |
| Cancel | `connection.cancel()` attention (`:145-160`) | none | none | socket timeouts, `is_healthy` flag | `ROLLBACK` spawned on drop | n/a |
| Migration lock | `sp_getapplock` / `sp_releaseapplock` (`mssql-adapter.ts`) | n/a | n/a | n/a | n/a | n/a |
| Streaming | chunked pause/resume, cancel in `finally` (`:255-285`) | row stream | same | n/a | n/a | n/a |
| Pool | tarn, validate `select 1`, optional `reset()` on release (`:334-356`) | sqlx pool | same | own | n/a | n/a |
| TLS default | tedious `encrypt: true`, `trustServerCertificate: false` (`connection.ts:1403-1456` at 5fe68234) | none: `Encrypt::NOT_SUPPORTED` (`establish.rs:18-25`) | `encrypt: On`, trusts any certificate | native-tls | n/a | n/a |
| Error numbers | `error.number` | `message()` only (`error.rs`) | `message()` only | mapped: 3902/3903/3971 transaction, 8169 conversion, 18456 login, 4060, 515 null, 1801, 2627 and 2601 unique, 547 FK, 1505, 2628 too long, 208, 207, 1205 deadlock, 5828 | n/a | n/a |
| Types | guessed per value (`:502-532`) | bool, float, int, str, uint only (`types/mod.rs:5-9`) | adds chrono, uuid, decimal, json | broad | n/a | n/a |

Kysely compiler specifics (`mssql-query-compiler.ts`): `offset ... rows` (`:16-19`), `merge` appends `;` (`:105-108`), a collation character check (`:110-122`). Identifier quoting is the default `"`, which works because the session has QUOTED_IDENTIFIER on. Adapter flags: `supportsTransactionalDdl` true, `supportsCreateIfNotExists` false, `supportsOutput` true, `supportsReturning` false.

Kysely's test setup (`docker-compose.yml:2-25`, `test-setup.ts:218-233`): `mssql:latest`, `MSSQL_PID: Express`, a sqlcmd health command under `/opt/mssql-tools18/bin` with `-C`, a one-shot service that runs `CREATE DATABASE kysely_test; ALTER DATABASE ... SET ALLOW_SNAPSHOT_ISOLATION ON; ... SET DELAYED_DURABILITY = FORCED`, and a tedious config with `trustServerCertificate: true`.

## 5. What Kiseri has to handle (dialect traps, probed on 2022)

| Trap | Evidence | Consequence |
|---|---|---|
| `cast(x as text)` fails (error 529) | probe b1 | the migrator needs the K122 `get_cast_data_type` hook to return `nvarchar(max)` |
| `timestamp` is rowversion: explicit insert fails (273), default insert works | probe b6 | the migration table's `executed_at` must be `datetime2` on MSSQL |
| no `boolean` (2715) | probe b6 | use `bit` |
| `varchar` without length is `varchar(1)` (2628 on truncation) | probe b6 | always emit a length |
| no `if not exists` on create table or index (156); `drop ... if exists` works | probe b6 | migrator and `create_table().if_not_exists()` need a dialect guard (Kysely: `supportsCreateIfNotExists` false) |
| no `limit` (102); `offset ... fetch` needs `order by` (102); `top(n)` works | probe b6 | compiler: `top` or `offset/fetch` with an order |
| no `on conflict`, no `returning`; `merge` works | probe b6 | compiler: `output`, `merge` |
| `() values ()` is a syntax error; `default values` works | probe b6 | compiler |
| 2098-parameter cap; 1000-row VALUES cap | probe b7 | document; split batches |
| isolation persists across pooled use | probe b8 | always send an explicit level on begin |
| no savepoint release | probe b5 | `release_savepoint` is a no-op (SQLx 0.6 does the same) |

Candidate K-rows for `architecture.md` "Differences with Kysely": placeholder `@P1` (Kysely `@1` fails on tiberius with 137); cancel by `KILL <spid>` and session discard (Kysely keeps the connection through an attention); migration-table column type; savepoint release no-op; explicit isolation on every begin; duplicate-key message rewritten.

## 6. Compose service

Verified in the running container: image, env, port mapping, the healthcheck command. Not verified: running through `docker compose`, `no-new-privileges`, the `cpus` and `mem_limit` limits, 1-CPU startup time.

```yaml
  mssql:
    <<: *common
    image: mcr.microsoft.com/mssql/server:${MSSQL_VERSION:-2022-latest}
    platform: linux/amd64
    container_name: kiseri-mssql
    ports:
      - "127.0.0.1:${MSSQL_PORT:-1433}:1433"
    environment:
      ACCEPT_EULA: "Y"
      MSSQL_PID: Developer
      MSSQL_SA_PASSWORD: ${MSSQL_SA_PASSWORD:-Kiseri_Passw0rd}
      MSSQL_MEMORY_LIMIT_MB: "1536"
    cpus: 2.0
    mem_limit: 2g
    volumes:
      - mssql_data:/var/opt/mssql
    healthcheck:
      test: ["CMD-SHELL", "/opt/mssql-tools18/bin/sqlcmd -C -S localhost -U sa -P \"$${MSSQL_SA_PASSWORD}\" -Q 'select 1' -b -o /dev/null"]
      interval: 5s
      timeout: 5s
      retries: 20
      start_period: 40s
```

- The image has no init directory, unlike the MySQL and Postgres services. Either let the suite create and drop its own databases as `sa` (like MySQL's root), or add a one-shot `sqlcmd` service that depends on `service_healthy` and runs `IF DB_ID(N'kiseri_test') IS NULL BEGIN CREATE DATABASE kiseri_test; ALTER DATABASE kiseri_test SET ALLOW_SNAPSHOT_ISOLATION ON; END` (this statement shape ran with rc 0 through sqlcmd).
- Snapshot isolation needs `ALLOW_SNAPSHOT_ISOLATION ON` on the database; the error with it off was not verified.
- `.env.example` would gain an `MSSQL_URL` line for the `sa` login and a `kiseri_test` database. The password must meet the SQL Server policy (8+ characters, mixed classes).
- Add a `mssql_data` named volume.

## 7. CI

House style: `ci-rust.yml` service blocks (lines 180-295) with a matrix and health options (Postgres 17/18/19, MySQL 8.4/9.7, MariaDB 10.11/11.4/11.8). Support windows (Microsoft Learn lifecycle pages, checked 2026-12-22, dates as displayed by Microsoft, which end at 6:59:59 AM UTC, so the Pacific calendar day is the day before):

| Version | Start | Mainstream ends | Extended ends |
|---|---|---|---|
| 2019 | 2019-11-04 | 2025-03-01 | 2030-01-09 |
| 2022 | 2022-11-16 | 2028-01-12 | 2033-01-12 |
| 2025 | 2025-11-18 | 2031-01-07 | 2036-01-07 |

Proposed matrix: `2019-latest`, `2022-latest`, `2025-latest` as service containers on `ubuntu-latest` (Ubuntu 24.04; public repos get 4 vCPU / 16 GB per <https://docs.github.com/en/actions/using-github-hosted-runners/using-github-hosted-runners>). Env: `ACCEPT_EULA=Y`, `MSSQL_PID=Developer`, plus the SA password variable (throwaway, policy-compliant). Health command as in section 6, with `--health-interval 10s --health-retries 20`. The same pattern is documented by Atlas (<https://atlasgo.io/guides/testing/github-actions>). Not verified: an actual Actions run, and the 2019 and 2025 images (only 2022 ran here).

Cost: three more service jobs, images about 0.4 to 0.5 GB, startup about 15 s on a fast machine.

## 8. Verdict

| Option | Verdict | Why |
|---|---|---|
| tiberius 0.13 `rustls`+`tds80` | recommended | maintained, small tree, error numbers, probed end to end, MSRV 1.88; cancel and savepoint gaps are worked around in the driver |
| tiberius default (native-tls) | alternative TLS | avoids aws-lc but needs OpenSSL dev libs on Linux; matters for `cargo zigbuild` with glibc 2.17 (`.github/workflows/release.yml:87-123`), not tried |
| mssql-tds 0.5 | runner-up | best cancel and transaction story, but tokio `full`, OpenSSL on Linux, undeclared MSRV, fast churn, large low-level API |
| mssql-rs 0.5 | out | MSRV 1.95 vs repo 1.90 |
| sqlx-oldapi | rejected | a whole sqlx 0.6 fork, no error numbers, trusts any certificate |
| sqlx-sqlserver | rejected | MSRV 1.94, 559 downloads |
| odbc-api | rejected | needs a driver manager and a proprietary driver; sync |
| mssql-client | watch | young, unprobed |
| Quaint, SeaORM X, Diesel | not available | unpublished, closed, no backend |

## 9. Recommendation

- Crate: `tiberius = { version = "=0.13.0", default-features = false, features = ["rustls", "tds80"] }`. Skip the `chrono`, `time` and `rust_decimal` features and decode raw `ColumnData` (Date days, Time increments, Numeric) into the types Kiseri already uses.
- Runtime: tokio inside `kiseri-mssql` for the task-per-statement design (tiberius itself is runtime-neutral, verified on smol and futures-executor).
- TLS: `rustls` (aws-lc-sys, deny-clean) or OpenSSL; see the second decision below. `trust_cert()` is required against the auto-generated server certificate. Strict (TDS 8) is a 2025-only path and untested.
- Pool: own deadpool-core 0.13 manager (workspace `Cargo.toml:32`). Recycle with `select 1`; tiberius has no reset API. Always begin with an explicit isolation level (ReadCommitted default).
- Savepoints: T-SQL `save transaction <name>` and `rollback transaction <name>`; release is a no-op.
- Cancel: `before_query` reads `@@spid` once; `CancelQuery` and `KillSession` both run `KILL <spid>` from a control connection and discard the session; `IgnoreQuery` drops the held task. `command_timeout` poisons the connection safely.
- Compiler: placeholder `@P1`, `OUTPUT` for returning, `top`/`offset fetch`, `merge`, no `if not exists`.
- Compose and CI: sections 6 and 7.

### Open decisions

```text
Unclear: engine for kiseri-mssql (tiberius, mssql-tds, or mssql-rs with an MSRV bump). A wrong pick means a rewrite of the driver's core and a re-probe of cancel, TLS and savepoints.

1. tiberius 0.13 (rustls, tds80): proven, small, MSRV 1.88; cancel via KILL <spid>, savepoints via T-SQL  [recommended: only maintained pure-Rust client with a production record, and the engine stays private to kiseri-mssql so it can be swapped]
2. mssql-tds 0.5 (Microsoft): native attention cancel that keeps the connection; tokio full, OpenSSL on Linux, no declared MSRV, five releases in 11 weeks
3. Other: reply with the design you want
```

```text
Unclear: C code in TLS (aws-lc-sys through rustls, or OpenSSL through native-tls). A wrong pick means a release-build break or a rule rewrite: crates/AGENTS.md says "never aws-lc-rs or native-tls", written for MySQL.

1. rustls with aws-lc-sys: no system library, deny-clean; the rule in crates/AGENTS.md gets a kiseri-mssql exception; cross-build with zigbuild untried  [recommended: avoids a system OpenSSL on every release target]
2. native-tls (OpenSSL on Linux): breaks the "never native-tls" rule and needs OpenSSL dev libs in the glibc 2.17 zigbuild images
3. Other: reply with the design you want
```

```text
Unclear: what CancelQuery does on MSSQL. A wrong pick means a cancelled query either kills the session or leaves a desynced connection.

1. KILL <spid> from a control connection and discard the session: works today (error 596, probed); costs the session and an open transaction; a K-row difference from Kysely  [recommended: the only cancel that is correct today with tiberius]
2. Wait for upstream tiberius#459 (attention): would keep the connection; no release date
3. Other: reply with the design you want
```

```text
Unclear: placeholder form and migration table type. A wrong pick means emitted SQL that fails on the server or a migration table that cannot be written.

1. @P1 placeholders (forced by tiberius) and datetime2 for executed_at via the K122 hook; two K-rows  [recommended: the only forms that ran]
2. Kysely's @1: fails with 137 on tiberius
3. Other: reply with the design you want
```

```text
Unclear: CI version window. A wrong pick means CI cost or an unsupported version in the matrix.

1. 2019, 2022, 2025 (all in support; 2019 extended until 2030)  [recommended: matches the three-version pattern of the other services]
2. 2022 and 2025 only: cheaper, drops a version users still run
3. Other: reply with the design you want
```

```text
Unclear: connection URL form and credentials. A wrong pick means a CLI flag users script against.

1. mssql:// URL plus ADO-string passthrough (tiberius parses ADO and JDBC); SA password in compose follows the SQL Server policy, not kiseri/kiseri  [recommended: matches the other drivers' URL style, ADO covers Azure users]
2. sqlserver:// URL
3. Other: reply with the design you want
```

## 10. Unverified

- SQL Server 2019 and 2025 were not run (one-container rule). The 2025 native `json` type, TDS 8 Strict against a real strict server, and a CA-signed certificate through rustls were not tested.
- The sqlcmd path in the 2025 image rests on a web search, not a local run.
- `cargo zigbuild` of aws-lc-sys or OpenSSL for the release targets was not tried.
- The compose YAML was not run through compose; limits and `no-new-privileges` are untested.
- mssql-client and sqlx-oldapi were not run live; mssql-tds on Linux (OpenSSL) not run.
- `snapshot` access with `ALLOW_SNAPSHOT_ISOLATION` off was not verified.
- Azure SQL Edge arm64 was not run.
- No Actions run; GitHub runner specs are from the docs page.
- 1205 (deadlock) is from Quaint's mapping and tiberius's `is_deadlock()`, not reproduced.
- Whether SQLx 0.6 returned an insert id (`scope_identity`) was not confirmed in the source read.
