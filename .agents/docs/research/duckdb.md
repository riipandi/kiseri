# DuckDB (`duckdb` crate) as a Kiseri driver

updated: 2026-12-21

Research for roadmap DR-2 (target v0.6.0). Versions and dates from the crates.io API, the GitHub API, and the docs at duckdb.org (all fetched 2026-12-21; the owner's reference is <https://duckdb.org/docs/2.0/clients/rust/overview>). Sources read from the downloaded `.crate` files of `duckdb` 1.20001.0, `libduckdb-sys` 1.20001.0 (with its `duckdb.tar.gz` source bundle), `duckdb-neo` 0.20001.0, and `async-duckdb` 0.3.1, each unpacked in its own directory. Run on aarch64-apple-darwin with Rust 1.100.1 (10 cores, load average 10 to 18 from other processes), plus Rust 1.90.0 for the MSRV check, a cross build to x86_64-apple-darwin, and Docker (linux/arm64, rust:1.90-bookworm). Scratch (outside the repo, deleted afterwards): `scratchpad/build/{quack,quack-min,neo,neo-min,msrv,rq,linuxbuild}`, `scratchpad/dl/`.

## Answer in one paragraph

Use the sync `duckdb` crate, wrapped the way `kiseri-sqlite` wraps `rusqlite` (one connection on a thread of its own). `duckdb` 1.20001.0 (2026-11-20, MIT, MSRV declared 1.88, checked on 1.90.0) bundles DuckDB v2.0.1 (an LTS release, supported until at least October 2027), is a rusqlite-shaped wrapper by DuckDB Labs, releases within days of each DuckDB release, and has `interrupt_handle()` (cancellation works), `try_clone()` (several connections to one database, including an in-memory one), and `Send` but not `Sync` connections. It has no async API; `async-duckdb` 0.3.1 is a sed-edit of `async-sqlite` (7 stars) and adds nothing Kiseri's own worker would not. The costs are large and measured: the `bundled` build is 2m57s cold (1285 s CPU, 1.1 GB peak RSS) against 18 s for `rusqlite` bundled, a release binary of 60 MB (47 MB stripped) against 2.3 MB, and an `arrow` 60 dependency that cannot be turned off (63 crates in the normal graph with `default-features = false`, 14 for `rusqlite`). `cargo deny` with the repo's `deny.toml` passes (licenses, bans, sources, advisories) once `default-features = false` drops the `download-lib` build dependency (`ureq`, `rustls`, `aws-lc-sys`). The fit with Kiseri's driver contract has real gaps that decide the design: **DuckDB has no `SAVEPOINT`** (a parse error, and the error aborts the open transaction), the crate's `is_autocommit()` is hard-coded to `true`, its `query` materializes the whole result (1.5 GB for 60M rows against 42 MB for `stream_arrow`), DML and DDL return a one-column `Count` result so `column_count() == 0` no longer separates readers from writers, there is no `last_insert_rowid`, and the error type is lost: the wrapper keeps `ErrorCode::Unknown` and the message, so the constraint kind (unique, not null, foreign key, check) has to be read from the message text. A bundled build also **downloads extensions at run time** by default (`icu` and, without the `json` feature, `json` landed in `~/.duckdb/extensions/v2.0.1/` during these runs), so the driver must turn autoload off and the crate must be built with `json`. The alternative, `duckdb-neo` 0.20001.0 (same repo, same engine, beta, v2 C API), has structured error categories, 17 normal crates, no Arrow, and `jiff` support, but is a columnar chunk API, has no appender, is 2 months old, and its C API is declared not yet stable by DuckDB; revisit it when it leaves beta.

## 1. Candidates

| | `duckdb` (duckdb-rs) | `duckdb-neo` | `async-duckdb` | linked `libduckdb` (no `bundled`) |
| --- | --- | --- | --- | --- |
| Version (date) | 1.20001.0 (2026-11-20) | 0.20001.0 (2026-11-20; first release 2026-10-22, 4 releases) | 0.3.1 (2026-01-13) | same crate, `default` features |
| Engine | DuckDB v2.0.1 (`duckdb::Connection::version()` printed `v2.0.1`, `pragma_version()` source id `8d78114e90`; pin `.duckdb-release`: `DUCKDB_RELEASE_COMMIT=8d78114e90a53823803660bf821f6073ac87da8c`, `DUCKDB_RELEASE_VERSION=v2.0.1`) | same `libduckdb-sys`, v2 C API | `duckdb ^1.4.0` | the prebuilt `libduckdb` of the same release |
| License | MIT (crates.io; `LICENSE`: "Copyright 2021-2026 Stichting DuckDB Foundation") | MIT | MIT | MIT |
| Maintenance | `duckdb/duckdb-rs`, 1000 stars, 35 open issues, pushed 2026-12-18 (`main` is now the 2.1 line with betas: commits "main to 2.1, beta releases (#992)"); 15 crate releases in 2026 | same repo and cadence | `jessekrubin/async-duckdb`, 7 stars, 0 open issues, pushed 2026-07-30 | |
| Recent downloads (crates.io) | 3.66M (`libduckdb-sys` 3.68M) | 8.4k | 1.45k | |
| MSRV | `rust-version = "1.88"`; `cargo +1.90.0 check` passes; rolling: 1.85.1 for 1.5.x, 1.88 since 1.10506.1 (crates.io versions API), docs.rs: "changes only when the encoded DuckDB major/minor version changes" | 1.88 | none | |
| Normal graph (`cargo tree -e normal`, unique name+version, no root) | 63 with `default-features = false` + `bundled`; 94 with build dependencies; 114 with default features (adds `ureq`, `rustls`, `aws-lc-sys`, `webpki-roots`, build only) | 17 with `bundled`, `jiff`, `uuid`; 50 with build dependencies | adds `crossbeam-channel`, `futures-*` | |
| Mandatory heavy dependency | `arrow` 60 (`default-features = false`, `prettyprint`, `ffi`; Cargo.toml of `duckdb`) and, through it, `chrono` 0.4.46 | none (`arrow-array` is a dev-dependency) | | |
| `cargo deny` (repo `deny.toml`, run 2026-12-21) | licenses, bans, sources, advisories all ok (the `chrono` unmaintained ignore, RUSTSEC-2026-0543, covers `arrow`'s `chrono`; its comment names only `turso_core` today). With default features licenses are also ok | licenses ok; **advisories fail**: `paste` 1.0.15 unmaintained (RUSTSEC-2024-0436) | | |
| Binary and build | see 1.2 | not built bundled; linked build 30 s | | linked: 30 s build, `libduckdb.dylib` 134 MB (41 MB `.tar.gz`) next to the binary, `DYLD_FALLBACK_LIBRARY_PATH` needed at run time |

Release cadence of `duckdb` (crates.io versions API, `created_at`): 1.4.4 2026-01-26, 1.10500.0 03-11, 1.10501.0 03-23, 1.10502.0 04-14, 1.10503.0 05-21, 1.10503.1 05-22, 1.10504.0 06-17, 1.4.5 06-17 (LTS line), 1.10505.0 07-22, 1.10506.0 09-30, 1.10506.1 10-16, 1.20000.0 10-22, 1.20000.1 10-28, 1.20000.2 11-13, 1.20001.0 11-20. Each follows a DuckDB release (v2.0.0 on 2026-10-21, v2.0.1 on 2026-11-20 per the GitHub releases API), gap Jul 22 to Sep 30 aside. Version scheme from 1.5.0: `1.<major><minor 2 digits><patch 2 digits>.x`, so `1.20001.0` is DuckDB 2.0.1 and `1.10506.1` is 1.5.6; duckdb.org's own advice is a tilde pin, `~1.20001.0` (overview page). The crate is semver `1.x` while the engine is 2.x, so Cargo's resolver offers no protection against an engine bump: pin exactly, as `turso` is.

DuckDB 2.0.0 (announcement <https://duckdb.org/2026/10/21/announcing-duckdb-200.html>, 2026-10-21): LTS "until at least October 2027"; 1.4 LTS "until November 17, 2026" (already past), 1.5 extended to March 2027; **files created by 2.0 cannot be read by 1.x**, 2.0 reads and writes older files and keeps their format; the C API v2 "is not yet stable"; "Amalgamation builds and macOS x86_64 are deprecated"; the PEG parser is the default; ICU is removed from the build (timezones are built in).

### 1.1 What `bundled` and linking do (`libduckdb-sys` 1.20001.0)

- `bundled` compiles `duckdb.tar.gz` (the DuckDB C++ sources, 4594 files, in the 9.2 MB `.crate`; crates.io's limit is 10 MB) with the `cc` crate (`build_bundled_cc.rs`: C++17, `NDEBUG` in release, only the `core_functions` extension plus `parquet`, `json`, `icu` when their features are on). `bundled-cmake` and the `httpfs`, `icu`, `tpch`, `tpcds`, `autocomplete` features need a git checkout, not crates.io.
- `duckdb`'s `default = ["libduckdb-sys/default"]`, and that default is `capi-v1, vcpkg, pkg-config, download-lib`: without `bundled`, the build **downloads a prebuilt `libduckdb`** from `install.duckdb.org/v2.0.1` (`build_linked.rs`, `.duckdb-release`); my first build (default features) also compiled `ureq`, `rustls`, `aws-lc-sys` as build dependencies. `default-features = false` removes them. Opt-outs: `DUCKDB_LIB_DIR` (+ `DUCKDB_INCLUDE_DIR`), `DUCKDB_DOWNLOAD_LIB=0`, `DUCKDB_STATIC`. The troubleshoot page (<https://duckdb.org/docs/2.0/clients/rust/troubleshoot>) says cross-compiling with `bundled` is "best-effort".
- The bundled build sets `DUCKDB_EXTENSION_AUTOINSTALL_DEFAULT=1` and `DUCKDB_EXTENSION_AUTOLOAD_DEFAULT=1` (`build_bundled_cc.rs`): see 4.5.
- Licenses beyond Rust crates: DuckDB's own is MIT. The bundled C++ third-party code (`third_party/*/LICENSE` at tag v2.0.1, read through the GitHub API): MIT (fmt, fsst, httplib, hyperloglog, jaro_winkler, pcg, skiplist, utf8proc, vergesort, yyjson, brotli, fast_float, miniz), Apache-2.0 (fastpforlib, parquet, tdigest, thrift; mbedtls is "Apache-2.0 OR GPL-2.0-or-later"), BSD (lz4, re2, snappy, zstd), Boost (ska_sort), zlib-style (pdqsort), concurrentqueue (BSD-2 and MIT). `cargo deny` cannot see these. A release archive with a bundled DuckDB carries them, so the notices need a home (attribution: MIT and BSD ask for the notice in binary distributions; not a legal opinion).

### 1.2 Runs

Cold builds bypass the machine's compile caches: this machine's `~/.cargo/config.toml` sets `rustc-wrapper = "kache"` and `HOST_CC = "kache cc"`, and the first build (3m18s, 1228 s CPU) ran through them. The numbers below are with `PATH` stripped of `kache/shims`, `CC=/usr/bin/cc`, `CXX=/usr/bin/c++`, `RUSTC_WRAPPER=` and a fresh target dir; a build that went through the shims finished in 56 s because objects were cached, so build times quoted from a developer machine here would mislead.

| Build (release, aarch64-apple-darwin) | Wall | CPU (user) | Peak RSS | Binary |
| --- | --- | --- | --- | --- |
| `duckdb` `bundled`, default features (opens in-memory db, `create table`, `insert`, `select`) | 3m18s (through `kache`) | 1228 s | | 59 MB, 46 MB stripped |
| `duckdb` `default-features = false`, `bundled`, `json`, `uuid`, `serde_json`, cold, no caches | 2m57s | 1286 s | 1.1 GB | 60 MB, 47 MB stripped |
| same, `--target x86_64-apple-darwin` (cross, from arm64) | 3m22s | 1254 s | | 61 MB, Mach-O x86_64; **not run** (no Rosetta here: "Bad CPU type in executable") |
| `rusqlite` 0.44.0 `bundled` (same program shape), cold | 18 s | 19 s | 0.6 GB | 2.3 MB, 2.1 MB stripped |
| `duckdb-neo` linked (default features, downloads `libduckdb`) | 30 s | | | 582 KB + `libduckdb.dylib` 134 MB |
| `cargo +1.90.0 check`, `duckdb` with `default-features = false` + `uuid`, `serde_json` | 18 s | | | passes (no C++ compiled) |

Platform table:

| Target | Evidence |
| --- | --- |
| `aarch64-apple-darwin` | Built bundled and ran: every experiment below. |
| `x86_64-apple-darwin` | Cross-built bundled (above), not run. DuckDB 2.0.0 announcement calls macOS x86_64 "deprecated". duckdb-rs CI has no macOS x86_64 job (`.github/workflows/rust.yaml`: linked-mode tests on Linux x86_64, macOS arm64, Windows x86_64; bundled CMake on Linux, macOS, Windows, Linux arm64; MSRV; ASan). |
| `aarch64-unknown-linux-gnu` | Built and ran in Docker (linux/arm64, `rust:1.90-bookworm`, rustc 1.90.0, 2 CPUs): `default-features = false`, `bundled`, `json`, `uuid`, `serde_json`, 17m14s wall (1705 s user), 55.7 MB binary, printed `Harry Potter v2.0.1`; links dynamically to `libstdc++.so.6`, `libgcc_s`, `libc`, `libm` (`ldd`), so the release archive needs a glibc and libstdc++ at least as new as the build image's. This also proves the full bundled build on Rust 1.90.0. |
| `x86_64-unknown-linux-gnu` | Not built or run here (the Docker VM is arm64; emulation would take hours). duckdb-rs CI tests it in linked mode and runs the bundled `cc` backend tests on Linux (`Test bundled (cc) extensions`). docs.rs builds on it (33 s average). |
| `x86_64-pc-windows-msvc` (in `deny.toml`'s graph, not a release archive) | not tried; CI covers it linked and CMake. |

## 2. API shape (`duckdb` 1.20001.0)

Against rusqlite, the shape the repo already wraps (`crates/kiseri-sqlite/src/worker.rs`):

| | rusqlite 0.44 (as used in `worker.rs`) | `duckdb` 1.20001.0 |
| --- | --- | --- |
| Open | `Connection::open`, `open_in_memory` | same, plus `open_with_flags(path, Config)` (`lib.rs:366,394`); `Config::access_mode(AccessMode::ReadOnly)`, `threads`, `max_memory`, `enable_external_access`, `enable_autoload_extension`, `with(key, value)` (`config.rs:56-118`) |
| Prepare, cache | `prepare`, `prepare_cached` | `prepare`, `prepare_cached` (default capacity 16, `lib.rs:155`, `cache.rs:39`) |
| Params | `params!`, `params_from_iter` | `params!`, `Params` for slices of `&dyn ToSql`, `[T; N]`; `$1`, `?`, `?1` and `$name` all bind (run) |
| Rows | `Rows::next`, `Row::get_ref -> ValueRef` | `Rows::next`, `Row::get_ref -> ValueRef`, `Row::get::<Value>` (`row.rs:329,361`); `Value` and `ValueRef` are `#[non_exhaustive]` |
| Affected rows | `execute() -> usize`, `last_insert_rowid()` | `execute() -> usize` (`duckdb_rows_changed`); **no `last_insert_rowid`** (`SELECT last_insert_rowid()` is a catalog error, run); use `RETURNING` |
| `execute` on a reader | `ExecuteReturnedResults` error | `Ok(0)` for `SELECT 1` (run) |
| Transactions | `Transaction`, `Savepoint` | `Transaction` (`BEGIN TRANSACTION`/`COMMIT`/`ROLLBACK`, `DropBehavior`, `transaction.rs`); **no savepoint API and none in the engine** (run: `Parser Error: syntax error at or near "SAVEPOINT"`) |
| `is_autocommit` | real | `InnerConnection::is_autocommit` returns `true` always (`inner_connection.rs:259-262`); the `duckdb_` C API has no such call (`duckdb.h` and `duckdb_v2.h` have no autocommit entry); `current_transaction_id()` returns a new id for each statement in autocommit and a stable one inside a transaction (run: 36 then 38, 38) |
| Cancellation | `InterruptHandle::interrupt()` | `Connection::interrupt_handle() -> Arc<InterruptHandle>`, `Send + Sync`, no-op after the connection dropped (`inner_connection.rs:337-354`, `progress.rs:287`) |
| Several connections to one db | not in rusqlite (`open` twice) | `Connection::try_clone()` shares the `Arc<Mutex<DatabaseHandle>>` (`inner_connection.rs:127`, `lib.rs:726`) |
| Thread safety | `Connection: Send + !Sync` | `unsafe impl Send for Connection {}`, `RefCell` inside, so `!Sync` (`lib.rs:298-304`); `Appender: Sync + !Send`; `InterruptHandle: Send + Sync` |
| Bulk load | none | `Appender` (`appender/mod.rs`), `appender-arrow`; constraint errors surface at `flush`, and errors from the flush on drop are discarded (`appender/mod.rs:13-24`) |

### 2.1 Results: row API, Arrow, and streaming

- `Statement::query` runs `duckdb_execute_prepared` and so **materializes the result** before the first row (`raw_statement.rs:158-170`). Run (60M-row `range`, two columns): `query` then read one row: 3.5 s, 1.53 GB peak RSS; `stream_arrow` then read one batch: 0.03 s, 42 MB (2048 rows per batch).
- `Statement::stream_arrow` runs `duckdb_execute_prepared_streaming` (`raw_statement.rs:172`) and yields `Result<RecordBatch>` items in this version (the docs page still says "panics"; issue #916 is open for the code on `main` before the fix, and the doc comment at `statement.rs:140-156` says errors come as `Err`).
- Row-level streaming without Arrow: call `stmt.stream_arrow([])`, drop the iterator, then `stmt.raw_query()` and read `Rows`: it read 5000 rows of the 60M-row query in 41 MB (run, `bin/rowstream.rs`). It is not documented as a supported use.
- A statement that holds an open result blocks the connection: while the `Statement` is alive after a streaming execution, the next statement on that connection fails with `Resource In Use Error: connection has an open result; drain or destroy it before starting a new query` (run); dropping the stream and the statement frees it. Dropping an unfinished streaming `SELECT` is fine; an unfinished `INSERT ... RETURNING` stream still wrote all 1000 rows (run), since the single batch ran to completion.
- Every value is decoded through Arrow: `ExecutedResult` turns each DuckDB data chunk into an Arrow `StructArray` (`executed_result.rs:252-262`), and `ValueRef` borrows from it. That is why `arrow` cannot be dropped.
- Result shape of non-readers (run, `bin/shape.rs`): `INSERT`, `UPDATE`, `DELETE`, and `CREATE TABLE` return one column named `Count` (`INSERT`, `UPDATE`, `DELETE` carry the row count as one `BigInt` row; DDL has no row), `BEGIN`, `COMMIT`, `SET` return one column named `Success`, `PRAGMA version` returns three columns. `column_count()` is already 1 before execution. `kiseri-sqlite`'s `statement.column_count() == 0` test for a writer (`worker.rs:100`) does not carry over. `Statement::is_dml_statement` and the statement type exist inside the crate only (`raw_statement.rs:219`); exposing them is issue #962 (open) and PR #991 (merged 2026-12-17 on `main`, the 2.1 line). `CompiledQuery.query` (the `RootNode`, `crates/kiseri/src/query_compiler/compiled_query.rs:17`) tells the driver a statement is an insert, update, or delete when the builder made it; `sql::raw` leaves only the `Count` heuristic or `rows_changed`.

### 2.2 Value types (run: `bin/types.rs`, `Value` as printed by `{:?}`; `duckdb` with `json`)

| DuckDB type | `duckdb::types::Value` | Notes for a Kiseri `Value` |
| --- | --- | --- |
| BOOLEAN, TINYINT, SMALLINT, INTEGER, BIGINT | `Boolean`, `TinyInt`, `SmallInt`, `Int`, `BigInt` | `Bool`, `I64` |
| UTINYINT, USMALLINT, UINTEGER, UBIGINT | `UTinyInt`, `USmallInt`, `UInt`, `UBigInt` (18446744073709551615 read back) | does not fit `I64` above `i64::MAX`: a decode error or `Text` |
| HUGEINT, UHUGEINT | `HugeInt(i128)`, `UHugeInt(u128)` (top-level only; nested `UHUGEINT` above `i128::MAX` is lost, `types/mod.rs` notes) | no `i128` in Kiseri `Value`; `Text` or error |
| FLOAT, DOUBLE | `Float`, `Double` (`inf`, `NaN` pass through) | `F64` |
| DECIMAL(w,s) | `Decimal { width, scale, value: i128 }` | `rust_decimal` feature exists but Kiseri has no decimal `Value`; text or `F64` loses precision |
| VARCHAR | `Text` | `Text` |
| BLOB | `Blob` (a `BIT` string also reads as `Blob`) | `Bytes` |
| UUID | **`Text("a3bb189e-...")`** (Arrow `Utf8`), not bytes | parse into `Value::Uuid` |
| JSON | **`Text`** (Arrow `Utf8`) | parse into `Value::Json` |
| DATE | `Date32(i32)` days since 1970; `'infinity'::DATE` is `i32::MAX`; `DATE '-4000-01-01'` is `-2180498` | jiff `civil::Date` for years -9999..9999; beyond that a decode error |
| TIME | `Time64(Microsecond, i64)` | `civil::Time` |
| TIMETZ | `Time64(Microsecond, 34205000000)` for `09:30:05+02`: **the offset is dropped** | |
| TIMESTAMP, TIMESTAMP_S, TIMESTAMP_MS, TIMESTAMP_NS | `Timestamp(Microsecond \| Second \| Millisecond \| Nanosecond, i64)` | `civil::DateTime` |
| TIMESTAMPTZ | `Timestamp(Microsecond, i64)` in UTC (`'1991-07-31 09:30:05+02'` came back as `680945405000000`, 07:30:05Z); the Arrow type is `Timestamp(Microsecond, Some("UTC"))` | `Timestamp` |
| INTERVAL | `Interval { months, days, nanos }` | no Kiseri variant |
| ENUM | `Enum(String)` | `Text` |
| LIST, ARRAY | `List(Vec<Value>)`, `Array(Vec<Value>)` (nested works) | no Kiseri variant; JSON text via a cast in SQL |
| STRUCT, MAP, UNION | `Struct(OrderedMap)`, `Map(OrderedMap)`, `Union(Box<Value>)` | no Kiseri variant |
| GEOMETRY | `Geometry(Vec<u8>)` (WKB) | |

Binding (run: `bin/bind.rs`): `Value::{BigInt, Date32, Time64, Timestamp, Text, Blob, Double, Boolean, HugeInt}` bind into the matching columns, including `Text` into UUID, JSON, and DECIMAL columns by implicit cast; `ToSql for Value` rejects `List`, `Array`, `Struct`, `Map` (`to_sql.rs`: `test_value_to_sql_rejects_unsupported_variants`). The crate's own feature impls cover: `chrono` (`NaiveDate`, `NaiveTime`, `NaiveDateTime`, `DateTime<Tz>`, `Duration`; `types/chrono.rs`), `serde_json::Value` (text in, text or blob out; `types/serde_json.rs`), `uuid::Uuid` (text or 16-byte blob in; `types/from_sql.rs:286`), `rust_decimal`, `url`. **There is no `jiff` feature in `duckdb`** (Cargo.toml): the driver converts `Date32`, `Time64`, and `Timestamp` to and from jiff itself, as `kiseri-sqlite` converts text. `duckdb-neo` has a `jiff` feature (`DATE`, `TIME`, `TIMESTAMP`, `INTERVAL`) and `uuid`.

Statement metadata: `column_type(i)` reports Arrow types (`Utf8` for UUID and JSON, `Decimal128(38, 0)` for HUGEINT), so decoding must follow the per-value `Value` variant, not the column type.

## 3. Async

- `duckdb` has no async API; no Arrow Flight, no futures. DuckDB runs a query on its own native thread pool "sized by the `threads` option and shared by all connections to a database instance" (<https://duckdb.org/docs/2.0/clients/rust/connecting>), while the calling thread blocks.
- `async-duckdb` 0.3.1 (<https://crates.io/crates/async-duckdb>, 2026-01-13, MIT, 7 stars, 1.45k recent downloads, `duckdb ^1.4.0`): its README says "THIS IS A SED/AWK-ed VERSION OF RYAN FOWLER'S `async-sqlite` CRATE". `Client` is one connection on a background thread fed by a `crossbeam` channel (`client.conn(|conn| ...)`), `Pool` is several; its README: "POOLS CAN ONLY BE USED WITH `access_mode='read_only'`". It exposes closures over the sync `Connection`, no streaming, no interrupt, no Kiseri `Value`.
- Others on crates.io (`q=duckdb`, 2026-12-21): `rbdc-duckdb` 4.9.17 (an `rbatis` driver, 119 recent downloads), `better-duck-core` 0.1.0-beta.6 (Diesel-oriented), `frozen-duckdb` 2.0.4 (drop-in "prebuilt" replacement, 1.1k), `spiceai_duckdb_fork` 1.4.4, `uqa-duckdb`; no `tokio-duckdb`, `duckdb-async`, or `sqlx-duckdb` exists.
- Verdict: wrap the sync crate in `kiseri-duckdb` with the `kiseri-sqlite` pattern. `crates/kiseri-sqlite/src/driver.rs:90-114` (a `std::thread` per connection that runs boxed `FnOnce(&mut Connection)` commands), `channel.rs` and `oneshot.rs` (runtime-neutral bounded channel and reply slot), and `worker.rs` (`pump_chunks`, `run_stream`) apply as written: replace `rusqlite::InterruptHandle` with `duckdb::InterruptHandle` (same `interrupt(&self)`, `Arc`), replace `connection.is_autocommit()` (`driver.rs:201,377,382`) with the driver's own mark (3.4 below), and the crate stays runtime-neutral (`futures-core` only). `async-duckdb` would add a dependency to give up streaming, cancellation, and the `Value` mapping.

## 4. Concurrency model

Sources: <https://duckdb.org/docs/2.0/connect/concurrency> (fetched 2026-12-21) and runs (`bin/conc.rs`, `bin/lock.rs`, `bin/twice*.rs`, `bin/ddl.rs`).

1. **One writer process per file.** DuckDB "handles concurrent database access requests using file locks"; "one process can both read and write"; writing from several processes needs the new Quack remote protocol (client-server, preview since 1.5.3, "polished" in 2.0.0) or DuckLake over a Postgres catalog. Run, file `a.duckdb`, while one process holds it read-write: a second read-write open and a read-only open both fail with `IO Error: Could not set lock on file "...": Conflicting lock is held in <binary> (PID 20954) by user ariss. See also https://duckdb.org/docs/current/connect/concurrency`. While one process holds it **read-only**, a second read-only open works and a read-write open fails with the same error plus "However, you would be able to open this database in read-only mode". `AccessMode::ReadOnly` on `:memory:` fails: `Catalog Error: Cannot launch in-memory database in read-only mode!`.
2. **Many connections in one process: MVCC with optimistic concurrency.** "DuckDB supports multiple writer threads"; appends never conflict; conflicts arise "only when two threads attempt to edit (update or delete) the same row". The isolation is snapshot isolation ("repeatable reads" in PostgreSQL's terms, `.../sql/statements/transactions`); there is no isolation setting (`SET default_transaction_isolation` and `BEGIN ... ISOLATION LEVEL` are errors, run). Run on two `try_clone`d connections: an update of a row another open transaction updated fails `TransactionContext Error: Conflict on update!`; a `CREATE TABLE` of a name another open transaction created fails `TransactionContext Error: Catalog write-write conflict on create with "Schema\0main\0Table\0main\0u"`; both leave the failed transaction aborted (`Current transaction is aborted (please ROLLBACK)` on the next statement). Four threads on four clones inserting 500 rows each: 2000 rows, no error. A read inside a transaction keeps its snapshot (`before=100 after_other_commit=100`). The snapshot starts at the transaction's first statement, not at `BEGIN` (an update after another transaction's commit went through when it was the first statement: observed, not documented).
3. **In-memory databases.** `Connection::open_in_memory()` twice gives two separate databases (run: `Catalog Error: Table with name t does not exist!` from the second); `try_clone()` of one shares it; `Connection::open(":memory:shared")` twice in one process shares the named database (run).
4. **Opening one file twice in one process is silently wrong.** `Connection::open(path)` twice on the same file in one process succeeded for both, with two separate instances (the fcntl lock is per process, so the second does not conflict), the write of one was **not visible to the other, and one of two writes was lost** (run `bin/twice2.rs`: rows `[1, 1, 9, 200]` after both closed, the `100` insert gone). Kiseri's driver must hand out `try_clone()`s, never a second `open` of the same path; `duckdb-neo`'s `Environment` states "a file can be opened only once across its instances" and detects it (`environment.rs`), and the C API has `duckdb_get_or_create_from_cache` (`duckdb-rs` does not expose it, grep: no match).
5. **Extension auto-install at run time (side effect, measured).** Default config of the bundled build is `autoinstall_known_extensions = true, autoload_known_extensions = true` (run: `(true, true)`). `~/.duckdb/extensions/v2.0.1/osx_arm64/` appeared during these runs with `icu.duckdb_extension` (13 MB, 05:25) and `json.duckdb_extension` (41 MB, 05:39, from the build without the `json` feature), i.e. the first use of `json_extract_string` or a time zone downloaded a file from the extension repository and wrote into the user's home. With `json` linked statically the type and functions work without it; `icu` is still fetched for some operations. A database library should set `Config::enable_autoload_extension(false)` (`config.rs:56`) and consider `enable_external_access(false)`.
6. **Cancellation.** `InterruptHandle::interrupt` makes the running query fail with `DuckDBFailure(.., Some("INTERRUPT Error: Interrupted!"))` after 306 ms on a 300 ms timer (run); the connection works afterwards in autocommit; an interrupt while idle does nothing to the next query (run: `SELECT 43` ok). **Inside a transaction an interrupt aborts the transaction**: the next statement fails with `Current transaction is aborted (please ROLLBACK)`, and `ROLLBACK` works and removes the earlier insert (run).
7. **Failed statements abort the transaction (also in the engine, not a Kiseri choice).** A constraint violation, a parse error, and a catalog error each put an open transaction in the aborted state; `COMMIT` of an aborted transaction acts as a rollback and returns `Ok` (run: `commit after error: ok 0`, then 1 row, not 2). Kiseri's `DatabaseConnection::commit_transaction` contract says to return `TransactionAborted` in that case (`crates/kiseri/src/driver/mod.rs:179-181`), so the driver must track the failure itself (the `transaction_ended` hook, `kiseri-sqlite/src/driver.rs:492`).
8. **DDL is transactional** (run: `CREATE TABLE`/`ALTER TABLE ADD COLUMN` rolled back; an uncommitted table is invisible to another connection). The third-party Kysely dialect (`runoshun/kysely-duckdb`, `src/adapter.ts`) says `supportsTransactionalDdl` is `false`, which these runs contradict.
9. **Prepared statements survive DDL on another connection** (re-planned; `columns now: ["i", "k"]`).

## 5. Other candidates and verdicts

| Candidate | What it is | Verdict |
| --- | --- | --- |
| `duckdb` 1.20001.0 | the main wrapper (above) | **pick** |
| `duckdb-neo` 0.20001.0 | the same repo's wrapper over the v2 C API (README: "currently in beta"; `crates/duckdb-neo`). Chunk and vector API (`QueryResult::next_chunk`, typed `Vector<T>::reader()`, `get_value_slow` for the dynamic path), lazy results with `step`/`wait`/`drain`, `ArrowQueryResult`, `Environment` per process with file-conflict detection, `jiff`/`chrono`/`uuid`/`rust_decimal`/`r2d2` features, `InterruptHandle` (`Send + Clone`, weak), `Connection: Send + !Sync`, MSRV 1.88, MIT. Errors carry a code enum (`DuckDBError::{DatabaseConstraint, DatabaseTransaction, QueryParser, QuerySyntax, DatabaseCatalog, RuntimeInterrupt, InputOutOfRange, ...}`, `error.rs`) | Better error categories (run: constraint violations are all `DatabaseConstraint`; parse `QueryParser`; catalog `DatabaseCatalog`; interrupt `RuntimeInterrupt`), far smaller graph, no Arrow. Against: 4 releases in 2 months, 8.4k downloads, no appender, no statement cache, no transaction helper, DuckDB itself says the C API v2 is "not yet stable", `paste` unmaintained in the graph (needs a `deny.toml` ignore), columnar decoding is more code than `Row::get`. Revisit when it leaves beta |
| `libduckdb-sys` alone | raw C API bindings (v1 and v2), 3.68M recent downloads | possible, but writes all safety by hand: no |
| ADBC (`adbc_driver_manager` 0.24.0, Arrow-only) | loads a DuckDB ADBC driver at run time (`libduckdb`); Arrow batches only, no SQL parameter typing beyond Arrow, and `arrow-array >=58, <60` conflicts with `duckdb`'s `arrow` 60 if both are in one build | no: an Arrow-only client does not fit `Value`/`Row` |
| `quack_protocol` 0.7.0 | pure-Rust client for DuckDB's experimental Quack remote protocol, MIT, 934 recent downloads; no engine in the binary | interesting for a remote DuckDB, not for the embedded v0.6.0 target; preview protocol |
| `rbdc-duckdb`, `better-duck-core`, `frozen-duckdb`, `spiceai_duckdb_fork`, `uqa-duckdb`, `rudb-*` (a Rust reimplementation of the storage format, 0.9.x) | forks, ORM drivers, experiments | no: each is a layer or a fork over the same engine or unproven |
| Kysely | Kysely at `5c32a230ee780f3392460da41f6b756d665b27f6` has `src/dialect/{mssql,mysql,pglite,postgres,sqlite}` and **no DuckDB dialect**. Third-party: `kysely-duckdb` (runoshun, MIT, 30 stars, pushed 2026-05-04) compiles with `?` placeholders and `"` identifiers, `supportsReturning true`, `supportsTransactionalDdl false`, a no-op migration lock ("DuckDB only has one connection that's reserved by the migration system"), `getAutoIncrement` throws, introspects `information_schema` | a reference only; every divergence is a K-row candidate |

## 6. Errors: can Kiseri map constraint kinds?

- DuckDB has a C error-type enum (`duckdb_error_type`, 45 values: `DUCKDB_ERROR_CONSTRAINT = 18`, `TRANSACTION = 10`, `INTERRUPT = 29`, `PARSER`, `CATALOG`, `BINDER`, `OUT_OF_RANGE`, `CONVERSION`, `IO`, ...; `duckdb_result_error_type` since v1.1.0). **It has one `CONSTRAINT` value**: unique, primary key, not null, check, and foreign key all share it, in the v1 enum and in the v2 enum (`DatabaseConstraint`, run on `duckdb-neo`). So no DuckDB API gives the kind.
- The `duckdb` crate drops even the category for query errors. `Error::DuckDBFailure(ffi::Error, Option<String>)`, with `ffi::Error { code: ErrorCode::Unknown, extended_code: 1 }` for every execution failure (`libduckdb-sys/src/v1/error.rs`; `error.rs:result_from_duckdb_result` builds it from the `duckdb_state` and the message only). The error type is read only on the Arrow conversion path (`result_from_duckdb_error_data`, `error.rs`), which `execute`/`query` do not use. The only signal is the message prefix `"<Category> Error: "`.
- Messages on DuckDB 2.0.1 (run, `bin/errs.rs`), the strings a driver parses:

| Kind (Kiseri `DatabaseErrorKind`) | Message |
| --- | --- |
| `UniqueViolation` (primary key) | `Constraint Error: Duplicate key "id: 1" violates primary key constraint.` |
| `UniqueViolation` (unique constraint or index) | `Constraint Error: Duplicate key "name: Gryffindor" violates unique constraint.` |
| `NotNullViolation` | `Constraint Error: NOT NULL constraint failed: house."name"` |
| `CheckViolation` | `Constraint Error: CHECK constraint failed on table "house" with expression CHECK((points >= 0))` |
| `ForeignKeyViolation` (insert) | `Constraint Error: Violates foreign key constraint because key "id: 99" does not exist in the referenced table` |
| `ForeignKeyViolation` (delete or update of the parent) | `Constraint Error: Violates foreign key constraint because key "house_id: 1" is still referenced by a foreign key in a different table. If this is an unexpected constraint violation, please refer to our foreign key limitations in the documentation` |
| not a kind | `Parser Error: syntax error at or near "SELEC"`, `Catalog Error: Table with name nope does not exist!`, `Binder Error: ...`, `Conversion Error: Could not convert string 'abc' to INT32`, `Out of Range Error: Overflow in addition of INT32 (2147483647 + 1)!`, `TransactionContext Error: Conflict on update!`, `TransactionContext Error: Current transaction is aborted (please ROLLBACK)`, `INTERRUPT Error: Interrupted!`, `IO Error: Could not set lock on file ...`, `Resource In Use Error: ...` |

  Mapping: prefix `Constraint Error:` then contains `violates primary key constraint` or `violates unique constraint` (unique), `NOT NULL constraint failed` (not null), `CHECK constraint failed` (check), `Violates foreign key constraint` (foreign key). The same text-matching fragility applies as for SQLite's `constraint()`/`table()` (`kiseri-sqlite/src/error.rs:34-49`); the table name sits after `NOT NULL constraint failed: ` (`house."name"`) and after `CHECK constraint failed on table `, and the unique and primary-key messages name the column only. `DatabaseError::code()` can carry the prefix (`Constraint Error`), as SQLite carries its extended code; there is no numeric code. `Error::Cancelled` maps from `INTERRUPT Error`. A message-only mapping is also exposed to a future DuckDB rewording; `duckdb-neo`'s categories remove the prefix match but not the substring match for the constraint kind.

## 7. Mapping onto Kiseri's driver contract (`crates/kiseri/src/driver/mod.rs`)

1. `acquire_connection`/single connection: one worker thread with one `Connection` (the `kiseri-sqlite` shape) is the smallest fit and matches the third-party Kysely dialect. A pool of `try_clone()`d connections on worker threads works in-process (4) but needs the conflict retry story (`Conflict on update!` is a transaction error the caller must retry), and an in-memory database must come from one `open_in_memory()` plus clones.
2. `execute_query`/`stream_query`: materialized `query` for `execute_query`; `stream_arrow` plus `raw_query` or batch decoding for `stream_query`, one statement per query. A text with several statements run through `prepare` executes all but the last during `prepare` (run: `prepare("INSERT ... 7; INSERT ... 8")` inserted 7 and later counts showed 3 rows not 2), and `execute` of two statements returns the count of the last one: the compiler emits one statement, but `sql::raw` must be guarded.
3. `QueryResult.insert_id`: always `None` (no `last_insert_rowid`); callers use `returning`. `num_affected_rows`: `execute()` count or the `Count` row.
4. Transactions: `begin_transaction` can send `BEGIN TRANSACTION` or `BEGIN TRANSACTION READ ONLY` (run: a write inside fails `Cannot write to database "memory" - transaction is launched in read-only mode`); isolation levels are ignored as in `kiseri-sqlite`. A driver-held "in a transaction" mark replaces `is_autocommit`: set it before sending `BEGIN`, clear it on `COMMIT`, `ROLLBACK`, and `ABORT` (statement type 10 is `TRANSACTION` in `duckdb.h`, `DUCKDB_STATEMENT_TYPE_TRANSACTION`). Savepoints: the core compiles them as SQL (`architecture.md` K22, `transaction.rs:368`); DuckDB rejects them with a parse error that also aborts the transaction (run), so `savepoint` should fail before sending, with a clear error, or the driver should refuse nested savepoints.
5. Cancellation: `CancelStrategy::CancelQuery` and `KillSession` both map to `interrupt()` as for SQLite (no session to kill); an interrupt inside a transaction aborts it (4.6).
6. Migrations: the adapter's `supports_transactional_ddl` is true (4.8) and `supports_returning` true (`insert ... returning`, `update ... returning`, `delete ... returning`: run). The migration lock cannot use `select ... for update` (`Parser Error` at `FOR`); a lock row updated inside the migration transaction gives `Conflict on update!` to the second locker (run), and for a single process the lock is the one connection.
7. Introspection: `information_schema.tables`/`columns` and `duckdb_tables()`, `duckdb_constraints()`, `pragma_table_info('t')` all work (run); the introspector follows Postgres' `information_schema` shape, with DuckDB's own types.

## 8. SQL probes (run, `bin/sql.rs`, DuckDB 2.0.1), for the compiler comparison the roadmap asks for

| Statement | Result |
| --- | --- |
| `id INTEGER GENERATED ALWAYS AS IDENTITY`, `SERIAL`, `AUTOINCREMENT` | all rejected; `create sequence s1` + `default nextval('s1')` works; so `auto_increment` needs a sequence |
| `references a(id) on delete cascade` / `set null` | `Parser Error: FOREIGN KEY constraints cannot use CASCADE, SET NULL or SET DEFAULT` |
| `alter table ... add constraint ... check (...)` | `Not implemented Error: No support for adding CHECK constraints with ALTER TABLE` |
| `alter table ... add constraint ... foreign key` | `Not implemented Error: No support for adding FOREIGN_KEY constraints with ALTER TABLE` |
| `alter table ... add constraint ... unique`, `add column`, `drop column`, `rename`, `alter column set data type / set not null / drop not null / set default` | ok (with the limits DuckDB documents for tables with indexes: not exercised) |
| `create index ... where ...` (partial) | `Not implemented Error: Creating partial indexes is not supported currently` |
| `create index if not exists`, `create unique index`, expression index | ok |
| `generated always as (...) stored` | `Invalid Input Error: Can not create a STORED generated column!`; `virtual` ok |
| `select ... for update` | `Parser Error` |
| `insert ... on conflict (col) do update set ... = excluded.x`, `on conflict do nothing`, `insert or ignore`, `default values`, `returning` on insert, update, delete | ok |
| `update ... from`, `delete ... using`, `merge into`, `lateral`, recursive CTE, `rollup`, `ilike`, `nulls last`, `limit/offset`, `from t select *`, `->` and `->>` on JSON, `= any([..])` | ok |
| Identifier quoting | `"x"` ok; `` `x` `` also accepted; DuckDB is case-insensitive for identifiers even when quoted (<https://duckdb.org/docs/2.0/sql/dialect/postgresql_compatibility>) |
| Placeholders | `?`, `?1`, `$1`, `$name` ok; `$1` reused twice binds once (`select $1 + $1` with 21 gave 42) |
| Integer `/` | float division, `//` is integer division (same page) |

## Not verified

- `aarch64-unknown-linux-gnu`: see the platform table. `x86_64-unknown-linux-gnu` never built or run here; `x86_64-apple-darwin` built, never run.
- The crash safety of duckdb-rs issues that are open: #964 (`raw_bind_parameter` error path destroys the live statement, use-after-free; I did not reproduce it or check whether the `Params` path reaches it), #965, #966 (vector writes, extension side), #915 (`query_row` prepares and executes in two transactions, relevant with DuckLake only), #733 (internal error with several connections and an RTREE index).
- Nothing was run on DuckDB 1.x: "a parse error aborts the open transaction since 2.0", reported by third parties (`better-duck` PR #96, `duckdb-sqlalchemy` PR #220), was observed on 2.0.1 only, not compared with 1.x.
- The second-open data loss (4.4) was seen once, on macOS arm64, with the default `Config`; the cause (two engine instances, per-process file locks) is inferred, not read from engine source.
- Why `icu` was fetched at 05:25 is inferred from the file times and the queries run then (time zone and collation use); the engine source was not read.
- `stream_arrow` plus `raw_query` as a row stream is not an advertised use, and its behavior on a failing fetch (Arrow conversion error mid-stream) was not provoked.
- Performance beyond the two memory numbers: no throughput benchmark, no Appender run, no concurrent-writer contention test beyond four threads of 500 inserts.
- `duckdb-neo` was run only in linked mode on macOS arm64 (errors, interrupt, one chunk); its bundled build, `jiff` conversions, `step`/`wait`, and decoding of every type were not run. Its `paste` advisory and graph counts come from `cargo deny`/`cargo tree` on a scratch crate.
- The `kache` caches: the cold numbers above bypass them by `PATH` and `CC`; I did not confirm that nothing else cached C++ objects (the 56 s build that came out when the shims were reachable shows how large the effect is).
- `cargo deny` ran with the repo's `deny.toml` copied into a scratch crate, once for each graph, not inside the workspace; the advisory database was current on 2026-12-21.
- The DuckDB docs pages for Rust (`connecting`, `querying`, `data_import`, `result_handling`, `profiling`, `troubleshoot`) and the SQL pages were read through a summarizing fetch tool; claims taken from them are marked with the page, and those I could check in source or by running are marked with a run.
- Windows, `bundled-cmake`, `httpfs`, `parquet`, `appender-arrow`, `r2d2`, `polars`, `vtab`, loadable extensions: out of scope.
- `rudb-*`, `better-duck-core`, `frozen-duckdb`: described from crates.io metadata only.
