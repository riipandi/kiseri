# Turso (`turso` crate) as a Kiseri driver

updated: 2026-12-18T11:17:08+07:00

Research behind plan-00017; the owner's picks on its open questions are recorded there. Versions from the crates.io API on 2026-12-18; sources read from the downloaded `.crate` files of `turso` 0.8.4 and 0.9.0-pre.10 (with `turso_core` and `turso_sdk_kit` of the same versions), each unpacked in its own directory; upstream docs from <https://docs.turso.tech/llms.txt> (checked 2026-12-18) and upstream `COMPAT.md` at the tags `v0.8.4`, `v0.9.0-pre.10`, and `main` (`d2823a9`, 2026-12-18). Built and run on aarch64-apple-darwin with Rust 1.100.0; zigbuild and Docker (centos:7, glibc 2.17) for Linux. `Cargo.lock` of the repo has no `turso` entry yet, so "locked source" here means the pre.10 sources above. Scratch (outside the repo): `scratchpad/research-turso/` (`probe/`, `conf/`, `msrv/`, logs).

## Answer in one paragraph

`kiseri-turso` is feasible and the shared conformance suite passes on it: 113 of 113 cases (with `json`, `uuid`, `jiff`), on `:memory:` and on a file database, through a throwaway driver adapted from `kiseri-sqlite` (`scratchpad/research-turso/conf/`). It needs `turso =0.9.0-pre.10` with `default-features = false`, not 0.8.4: the `turso` 0.8.4 API has no `interrupt()` and its default build fails on Rust 1.100. The shape is the SQLite driver's, not an async-native one: the engine's futures are runtime-neutral, but a statement that does no I/O never returns `Pending`, so the driver must run each connection on its own thread to honour `CancelStrategy`. Three things the SQLite driver gets for free must be built by hand: extended result codes (the Rust error carries only a message), a check for a second statement in one query (the engine silently drops the tail), and a `commit` that notices a rollback-only transaction.

## Facts re-verified against `rust-drivers.md` and `architecture.md` D1/D2

| Claim in the repo | Result |
| --- | --- |
| Latest `turso` 0.8.4 (2026-11-20), 0.9.0-pre.9 (2026-12-07) | Moved: 0.9.0-pre.10 was published 2026-12-14 (crates.io API). Stable is still 0.8.4. |
| 0.8.4 does not build with default features on Rust 1.100 (E0308, `index_method/fts/directory.rs:345`, upstream #12747) | Confirmed: `cargo build --release` of `turso =0.8.4` exits 101 with that error; `default-features = false` builds. #12747 is still open (2026-12-18). docs.rs also failed to build 0.8.4 (`docs.rs/crate/turso/0.8.4/builds`, nightly 2026-11-19; reason not shown). |
| 0.9.0-pre.9 builds with defaults | Re-checked on pre.10: builds on 1.100.0 (170 s wall, 452 s user, release). Not re-checked on pre.9. |
| The default feature installs a global allocator | Confirmed, `turso-0.9.0-pre.10/src/lib.rs:35-37` (`#[global_allocator] static GLOBAL: mimalloc::MiMalloc`), feature `mimalloc` is in `default` (`Cargo.toml` `[features]`). Upstream asks whether it should be opt-in: #9147 (open since 2026-09-18). |
| Runtime-neutral, tokio only behind `sync` | Confirmed: no `tokio` in `cargo tree -e normal -i tokio` for default or `default-features = false`; `tokio` is `optional` and only in `sync = [...]` (`Cargo.toml`). The Turso docs install tokio for their examples (`docs.turso.tech/sdk/rust/quickstart.md`), which is the example runtime, not a requirement. Ran under a `std::thread::park` `block_on` and under a busy-polling no-op waker (`scratchpad/research-turso/coexist/src/main.rs`). |
| "Cancel: none in 0.8.4; 0.9.0-pre adds `interrupt()` and `set_query_timeout`" | Confirmed: `grep interrupt turso-0.8.4/src/*.rs` is empty (it exists in `turso_sdk_kit` 0.8.4 `rsapi.rs:1181` but the inner connection is private, upstream #9234). In pre.10: `connection.rs:520-564` (`set_query_timeout`, `set_progress_handler`, `interrupt`), `busy_timeout` at `:500-518` (also in 0.8.4). |
| "No savepoint helper" (`transaction.rs:543`) | The line is a comment in test code ("we don't have support for savepoints yet"); there is no helper, but `SAVEPOINT`, `RELEASE`, `ROLLBACK TO` run as SQL (probe, below). Kiseri sends them as statements anyway. |
| "A second write on a connection returns `SQLITE_BUSY` while a write statement is read" | Confirmed on pre.10: `insert ... returning` left open, then another `insert` fails with `Busy("cannot start a write statement - SQL statements in progress")`; a `select` still works. |
| "A write dropped half-way makes the transaction rollback-only" | Partly: an `insert ... values (20),(21),(22) returning x` dropped after the first row inside `begin` left all three rows in place and the transaction committable. Rollback-only did appear after an interrupted `update` inside `begin` (see "Cancellation"). `COMPAT.md` 192-201 says it depends on whether the engine opened a statement savepoint. |
| `rusqlite` bundled and `turso` link into one binary | Re-run with pre.10 and `rusqlite` 0.44.0: prints SQLite 3.55.0 (rusqlite) and 3.50.4 (turso) (`scratchpad/research-turso/coexist`). `turso` has no `links` key. |
| D2: `turso` pinned `=0.8.4` with `default-features = false` | Half stale. `default-features = false` and "runtime-neutral" stand; `=0.8.4` does not: no interrupt in the public API (above) and `Error` lacks `Mismatch` (added after 0.8.4, `lib.rs:117-120`). |
| `COMPAT.md` as a guide to SQL support | It lags the code. The `v0.8.4` file says `WITH RECURSIVE` is "not yet supported", window `lag`/`lead`/`ntile`/`percent_rank` missing, `FILTER (WHERE ...)` and `%` unsupported; all of these ran on 0.8.4 and pre.10 (`battery-084.log`, `battery-pre10.log`). Trust a probe, not the table. |

## 1. API shape (pre.10 sources)

| Item | Facts |
| --- | --- |
| Open | `Builder::new_local(path).build().await` (`lib.rs:190-210`, `339-367`) returns a `Database` (`Clone`, `Arc` inside, `lib.rs:373-376`). `":memory:"` is the in-memory form. `build` is `async` because it waits on IO completions; it needs no runtime. Options: `read_only(bool)` (`:294`), `experimental_*` switches, `with_encryption`, `with_io(IoBackend::{Default, Memory, Syscall, IoUring, IOCP, Other})` (`:282`). No `file:` URI or `mode=` parsing in the Rust builder; the path is passed whole. |
| Connections | `Database::connect()` is sync (`:384-390`), any number per `Database`. `:memory:` connections of one `Database` share one database (probe: `c2` sees `c1`'s table); two `Database`s do not. `Connection` is `Send + Sync` (compile-time assert, `connection.rs:71`) and `Clone` (clones share the engine connection, `:73-83`). Two `Database`s may open the same file in one process (probe: second one reads the first one's rows). |
| Runtime | None needed. `Statement::step` passes the task's `Waker` into the engine and calls `run_io()` itself (`lib.rs:427-447`). The engine spawns no threads (`thread::spawn` in `turso_core` only in tests). The `sync` feature does need tokio (`sync.rs:18,512,818`). |
| Run SQL | `execute(sql, params) -> u64` (rows changed), `query(sql, params) -> Rows`, `prepare(sql)`, `prepare_cached(sql)` (`connection.rs:124-135, 354-377`), `execute_batch` (runs every statement, takes an exclusive gate, `:146-152`). `Statement::{query, execute, column_count, column_name(s), columns() (name, decl_type), n_change}` (`lib.rs:449-614`). |
| Rows | Streaming: `Rows::next().await` steps the VM one row at a time (`rows.rs:51-84`), so a bounded-buffer stream works (conformance `ten_thousand_rows_arrive_in_bounded_chunks` passes). `Row::get_value(i) -> Value`, `Row::get::<T>(i)`. An open `Rows` holds a shared operation guard; `execute_batch` while one is open fails with `Misuse` (`connection.rs:580-612`). |
| Parameters | `IntoParams`: `()`, tuples, arrays, `Params::Positional(Vec<Value>)`, `Params::Named` (`params.rs`). `?`, `?NNN`, and `:name` bind positionally (probe); `$name` and `@name` do not (`Misuse("bind index 2 is out of bounds")`). Too few values bind NULL, too many fail with `Misuse`, as in SQLite. |
| Values | `Value::{Null, Integer(i64), Real(f64), Text(String), Blob(Vec<u8>)}` (`value.rs:5-11`); `TryFrom<u64>` errors above `i64::MAX`; `NaN` binds as NULL (probe). Text must be valid UTF-8; invalid bytes become U+FFFD (`COMPAT.md` 84-100). Kiseri's bool, JSON, UUID, and date bindings port unchanged from `kiseri-sqlite/src/worker.rs:23-54`. |
| Affected rows, rowid | `execute` returns the change count (pre.10 drains the rows of an `insert ... returning`; by the source diff 0.8.4 failed with `Misuse("unexpected row during execution")`, not run). `Connection::last_insert_rowid()` is per connection, not reset by a delete (probe). |
| Column metadata | `Statement::columns()`: name and `decl_type`. The engine upper-cases the five affinity names (`integer` reads back `INTEGER`) and keeps other spellings (`varchar(10)`, `date`); `sqlite_master.sql` is re-rendered (`varchar (10)`, `numeric (5, 2)`), not kept as typed (probe). |
| Dialect | `kiseri-sqlite` with `default-features = false` is enough: `SqliteDialect::new(driver)` took the throwaway driver unchanged. |

## 2. Transactions

| Item | Facts |
| --- | --- |
| Modes | `BEGIN`, `DEFERRED`, `IMMEDIATE`, `EXCLUSIVE` (the same as `IMMEDIATE`, WAL always on) and `BEGIN CONCURRENT` (`docs.turso.tech/sql-reference/statements/transactions.md`; `transaction.rs:10-31`). `commit`, `rollback`, `end`; a second `begin` fails `"cannot start a transaction within a transaction"`; `commit` or `rollback` with none open fails `"cannot ... - no transaction is active"` (probe). |
| Savepoints | `savepoint`, `release`, `rollback to` run, including quoted names (probe). They return `Busy` while a write statement is open on the connection (`COMPAT.md` 177-182). |
| After a failed statement | The transaction stays open and usable (probe: `autocommit=false` after a failed insert; `commit` succeeds). Same as SQLite, so `transaction_ended()` stays `false` apart from the rollback-only case below. |
| `Transaction` helper | `Connection::transaction(&mut self)`; dropping it only sets a `dangling_tx` flag that the next `query` or `execute` honours with a `ROLLBACK` (`transaction.rs:228-240`, `connection.rs:101-121`); probe: `is_autocommit()` is still `false` right after the drop. Kiseri must not use it: it needs `&mut Connection`, and the lazy rollback is exactly what `begin_transaction`/`Drop` must avoid. Use `execute("begin")` and queue `rollback` as `kiseri-sqlite` does. |
| Isolation | Default mode: one writer at a time (a second connection's `begin immediate` or write gets `Busy("database is locked")`, readers are not blocked; probe). `BEGIN CONCURRENT` is snapshot isolation with commit-time write-write conflict checks and needs `PRAGMA journal_mode = 'mvcc'` first (docs `.../transactions.md`, `.../tursodb/concurrent-writes.md`). `COMPAT.md` calls MVCC "production ready since 0.8.0" on the feature-status page, but several MVCC bugs are open (#12714, #13405, #7476). |
| MVCC, measured | Two connections, `begin concurrent`, disjoint rows: both commit. Same row: the second `update` fails immediately with `Error("Write-write conflict")` (a generic `Error` variant, not `Busy`), and the transaction is gone (`autocommit=true`, `commit` then fails "no transaction is active"). `begin concurrent` outside MVCC: `Error("Concurrent transaction mode is only supported when MVCC is enabled")`. A plain `begin` in MVCC mode with two writers: the second gets `Busy`. |
| MVCC is a file-format change | A file switched to `mvcc` creates `m.db-log`, reopens as `mvcc`, and `sqlite3` (system CLI) answers `file is not a database (26)`. A WAL-mode Turso file, with its `-wal`, reads and passes `integrity_check` in system `sqlite3`; header is `SQLite format 3` (probe). Turso does not checkpoint on close: the 4096-byte `.db` held no rows until the `-wal` (12 KB) was copied with it. |
| Drop | Not tested: what a `Connection` or `Database` dropped inside `begin` leaves for the next opener. In Kiseri the connection value's `Drop` must queue the `rollback` on the worker, as `kiseri-sqlite/src/driver.rs:369-388` does; `Connection::is_autocommit()` gives the `in_transaction` mark that `rusqlite`'s `is_autocommit` gave. |

## 3. Cancellation and timeouts

| Item | Facts |
| --- | --- |
| Interrupt | `Connection::interrupt()` (pre.10 only): "safe to call from another thread through a clone of the connection", a no-op when no statement runs (`connection.rs:554-564`; engine `turso_core/connection.rs:4868-4873`). The statement ends with `Error::Interrupt("interrupted")` (probe: endless recursive CTE ended 60 ms after `interrupt()`; the connection worked afterwards). An idle `interrupt()` does not poison the next statement (probe). |
| Also | `set_query_timeout(Duration)` (a wall-clock check per VM instruction; 200 ms limit fired at 200.5 ms), `set_progress_handler(ops, Fn() -> bool)`, `busy_timeout(Duration)` (sleeps 1, 2, ... 100 ms phases, `connection.rs:500-518`). |
| Why a worker thread | A statement without I/O never yields. Probe: `query()` of an endless recursive CTE did not return after 1.5 s on its own thread; polling it inline from the caller blocks that thread. The conformance case `a_dropped_long_query_is_interrupted` polls the future once, expects `Pending`, and drops it (`kiseri-conformance/src/cases/stream.rs:262-276, 297-320`), so inline execution hangs it. A dedicated thread per connection, with `block_on` of a park/unpark waker inside the worker, passes (`conf/src/worker.rs`). |
| Interrupt inside a transaction | Differs from SQLite. SQLite rolls the whole transaction back after an interrupted write. Turso rolls back the statement only, leaves the transaction open, and a later `COMMIT` fails with `Error("cannot commit - an unfinished write statement was abandoned")` and rolls the whole transaction back (probe `intr`; `COMPAT.md` 192-201). The next write in between succeeded (`Ok(1)`). The `SqliteDriver` doc sentence "SQLite rolls back ... the whole transaction" does not carry over. In Kiseri the cancelled connection is dropped and rolled back by `abort_query`/`Drop`, so only `commit_transaction` after a swallowed error can meet it: map that message to `TransactionAborted`. |
| `CancelStrategy` | `CancelQuery` and `KillSession` both call `interrupt()` until the worker finishes the command (same loop as `driver.rs:463-490`); `IgnoreQuery` lets the statement run. |

## 4. Errors

| Item | Facts |
| --- | --- |
| Type | `turso::Error` (`lib.rs:87-145`): `Busy`, `BusySnapshot`, `Interrupt`, `Error`, `Misuse`, `Constraint`, `Readonly`, `DatabaseFull`, `NotAdb`, `Corrupt`, `IoError(kind, op)`, `Mismatch`, `ConversionFailure`, `QueryReturnedNoRows`, `ToSqlConversionFailure`, plus batch variants. Every database variant holds only a `String`. The enum is not `#[non_exhaustive]` and gained `Mismatch` between 0.8.4 and pre.10, so a `match` needs a wildcard arm. |
| No extended result codes | The engine knows the kind (`turso_core::ConstraintKind::{PrimaryKey, Unique, ForeignKey, NotNull, Check, Trigger, ...}` and the table, columns, constraint name in `ConstraintViolation`, `error.rs:34-49`), but `From<LimboError> for TursoError` keeps only the message (`turso_sdk_kit/src/rsapi.rs:743-777`, `Constraint(violation.message)`). `Error::code()` has nothing to return. |
| Messages (probe, same as SQLite's) | `UNIQUE constraint failed: house.name`; a primary key violation reads `UNIQUE constraint failed: house.id`, so unique and primary key cannot be told apart (both map to `UniqueViolation` in Kiseri anyway); `NOT NULL constraint failed: wiz.fn`; `FOREIGN KEY constraint failed`; `CHECK constraint failed: yr > 0`; `datatype mismatch` (variant `Mismatch`); `no such table: nope`, `near "selec": syntax error` (variant `Error`). Formats at `turso_core/vdbe/execute.rs:4138-4158`, `translate/fkeys.rs:533`. `RAISE(abort, 'nope')` in a trigger is `Constraint("nope")` (kind `Other`). |
| Mapping that works | Variant `Constraint` plus message prefix (`UNIQUE constraint failed`, `NOT NULL constraint failed`, `FOREIGN KEY constraint failed`, `CHECK constraint failed`) gives `kind()`; the prefixes also give `table()` and `constraint()` exactly as `kiseri-sqlite/src/error.rs:33-51` does. `Interrupt` gives `Error::Cancelled`. The conformance suite passed with this (`conf/src/error.rs`). Codes: the suite asserts `code() == Some(profile.*_code)`, so the throwaway driver synthesized SQLite primary result codes from the variant (`"19"` constraint, `"1"` error, `"5"` busy, ...). |
| Alternative | Depend on `turso_core` directly and match `LimboError::ConstraintViolation`. Rejected here: `turso_core` is the engine's internal API (own IO setup, `Statement::step` with IO states), and the dependency is the one `turso` already wraps. |

## 5. SQL compatibility

Method: the shared conformance suite (113 cases) on a throwaway turso driver, plus 148 statements through the engine directly (`probe/src/bin/battery.rs`, results in `battery-pre10.log`, `battery-084.log`), plus extras (`extra.rs`).

Conformance: **113 passed, 0 failed** on pre.10 with `json,uuid,jiff` on `:memory:` (136 s wall in a debug build, dominated by `ignore_query_lets_the_statement_finish`, which alone takes 32 s on a 4-million-row CTE) and on a file database (16 s, CTE cut to 400,000 rows). It covers `returning`, upserts, recursive and materialized CTEs, window functions, set operations, `create table` with constraints and foreign keys, `alter table`, indexes, views, introspection, savepoints, migrations, seeds, streaming, and cancellation. Two things in the harness are not free, both listed below: the tail check (the case fails without it) and the codes.

Engine-only battery on pre.10 (9 of 148 failed; every failure is explained):

| Statement | Result |
| --- | --- |
| `returning`, `on conflict do update/nothing`, `insert or replace/ignore`, `update ... from`, CTE feeding `insert`, `default values` | ok |
| `with recursive`, `materialized` and `not materialized` | ok (also on 0.8.4, contrary to its `COMPAT.md`) |
| `row_number`, `rank`, `dense_rank`, `lag`, `lead`, `ntile`, `percent_rank`, `first_value`, named windows, `rows` and `range` frames, `agg() filter (where ...)`, `%` | ok on both versions |
| `->`, `->>`, `json_extract`, `json_set`, `json_object`, `json_each`, `json_group_array`, `json_tree`, `jsonb()` | ok |
| `create table` with `autoincrement`, collate, check, composite unique, `foreign key ... on delete cascade on update set null`; `strict`; `create table as`; temp tables | ok |
| Generated columns (virtual, stored, short form) | ok on pre.10; 0.8.4 refuses without `experimental_generated_columns` |
| `alter table` add column, add `not null default`, rename column, rename table, drop column | ok; drop of an indexed column fails with a clear message (SQLite too). `add constraint` and `alter column set not null` fail, as in SQLite |
| Indexes: unique, partial, expression, `if not exists`, drop | ok |
| Views (`create view`, `if not exists`, temp), triggers (`after insert` with a multi-statement body, `raise(abort, ...)`) | ok; `INSTEAD OF` triggers: `"INSTEAD OF triggers are not supported yet"` |
| `sqlite_master`/`sqlite_schema`, `pragma table_info`, `table_xinfo`, `foreign_key_list`, `index_list`, `index_info`, `index_xinfo`, `table_list`, `foreign_keys`, `user_version` | ok; `foreign_keys` defaults to off, as SQLite |
| `explain`, `explain query plan`, `analyze`, `reindex`, `savepoint`/`release`/`rollback to` | ok |
| `full`/`right outer join`, `lateral`, `nulls last`, row values | ok on pre.10 (0.8.4: `FULL OUTER JOIN requires an equality condition`, `lateral` syntax error) |
| `WITHOUT ROWID`, `VACUUM`, `ATTACH` | refused without `experimental_without_rowid`, `experimental_vacuum`, `experimental_attach` (builder switches) |
| `merge` | not SQLite; Kiseri's SQLite compiler does not emit it |

Differences from SQLite that can reach Kiseri users:

| Difference | Evidence | Effect |
| --- | --- | --- |
| A second statement in one SQL string is silently dropped | `select 1 from t; drop table t` returns ok and `t` still exists; `insert ... ; insert ...` inserts one row (probe). `prepare_single` goes through `Connection::prepare`, which ignores the tail (`turso_sdk_kit/src/rsapi.rs:1360-1369`); the tail position exists only in `prepare_first` (`:1414`), which the public `turso::Connection` does not expose (upstream #9234). | `a_second_statement_in_one_query_is_rejected` fails without a driver-side check (run: `NO_SCAN=1` in `conf`: FAILED, "a second statement must not run"). SQLite rejects it. The throwaway check is a quote- and comment-aware scan for a token after `;`. A real one must also let a trigger body through (`create trigger ... begin ...; end`): `kiseri-cli/tests/seed.rs:179` runs one, and migration files wrap it in `statement-begin`/`statement-end`. The rule is SQLite's `sqlite3_complete` (a `;` after `END` ends a trigger). Written: about 30 lines, trigger rule not written. |
| No extended result codes | Section 4 | `code()` is synthesized or `None`; `Profile.*_code` is a `&'static str`, so a `None` driver needs a harness change or synthesized codes. |
| MVCC conflict is `Error("Write-write conflict")` | Section 2 | No `DatabaseErrorKind` fits; `kind` is `Other`. |
| Interrupt in a transaction | Section 3 | Message of the failing `commit` is the only signal. |
| Declared types upper-cased, `sqlite_master.sql` re-rendered | Section 1 | Introspection text differs from SQLite's for the same DDL; the introspection cases passed. |
| `INSERT` rowid and changes | `last_insert_rowid()` persists after delete, `changes()` correct | none |
| Features behind switches | `views` (materialized), `custom_types`, `index_method`, `attach`, `vacuum`, `autovacuum`, `multiprocess_wal`, `without_rowid`, `mvcc_passive_checkpoint`, `encryption` (`lib.rs:171-335`); `triggers`, `strict`, `generated_columns` are now no-ops | A builder method per switch is public API; start with none |
| Speed | Release build, in-memory, same machine: 4,000,000-row recursive CTE 1.32 s vs rusqlite 0.49 s; 100,000 inserts in a transaction 71 ms vs 22 ms; scan of 100,000 rows 14 ms vs 4 ms; 1000 autocommit inserts to a WAL file 61 ms vs 46 ms (`coexist/src/main.rs`). Not a benchmark of record. | `slow_number` in the profile may need a smaller bound for CI in debug builds |

## 6. Build and packaging

| Item | `default-features = false` | default features |
| --- | --- | --- |
| Pins | `turso =0.9.0-pre.10` | same |
| Compile (release, M-series, `kache` compile cache in the shim so shared crates may be cached) | 62 s wall, 226 s user | 171 s wall, 452 s user (first build of the tree) |
| Zigbuild glibc 2.17, release, cold target | x86_64: 152 s; aarch64: 98 s | not built |
| Unique crates, `cargo tree -e normal` (root included) | 209 on the macOS host and on `x86_64-unknown-linux-gnu` (Linux adds `io-uring`) | 300 (host) |
| Binary (the 148-statement battery, release, no LTO; stripped) | 20.9 MB (17.4 MB); Linux x86_64 stripped 20 MB | 26.7 MB (21.8 MB). 0.8.4 `default-features = false`: 18.4 MB (15.4 MB) |
| C or C++ build | none | `libmimalloc-sys`, `simsimd` (`cargo tree -i`) |
| Global allocator | none | mimalloc, for the whole binary |
| Added by defaults | | `fts` (`tantivy`), `simd`, `tls-aws-lc` (only reaches `sync`), `mimalloc` |
| tokio | absent | absent |
| `turso_sdk_kit` build script | only does work on Windows (`build.rs`); bindgen is a build-dependency that is compiled but not run on Unix; no `libclang` needed on macOS (built here) | same |

Other facts:

- Platforms: ran (the 148-statement battery, plus `probe2` with file databases, WAL, and MVCC) on aarch64-apple-darwin; on aarch64 Linux built with `cargo zigbuild --target aarch64-unknown-linux-gnu.2.17` and run in `centos:7` (glibc 2.17, Docker Desktop VM kernel 6.18); on x86_64 Linux built with `x86_64-unknown-linux-gnu.2.17` (highest `GLIBC_` symbol 2.17) and run in `centos:7` under emulation (battery only). Upstream issue #9763 (linux-arm64 cannot open file databases, `statfs` of the shared WAL path) was not reproduced on that kernel; it is open (2026-12-02) and was seen on kernel 5.4. Windows and x86_64 macOS not built.
- MSRV: `turso`, `turso_core`, `turso_sdk_kit` declare none (edition 2021). The highest declared in the normal graph is `roaring` 0.11.5 at 1.90; with `rust-version = "1.89"` and resolver 3 cargo picked `roaring` 0.11.3 (1.82) and `cargo +1.89.0 build` of `turso =0.9.0-pre.10` succeeded (`msrv/`, 66 s). Kiseri's 1.89 holds today.
- License: `turso` MIT (crates.io). The graph is MIT, Apache-2.0, Unicode-3.0, ISC, BSD (bindgen, a build dependency), Zlib, Unlicense; no copyleft except `r-efi`'s `LGPL-2.1-or-later` as one alternative of an `OR` expression (Windows target only).
- Linking with `rusqlite`: no conflict (above). Both can be in the CLI.
- Docs: docs.rs has no build of `turso` 0.8.4 (and `doc_status: false` for pre.10); read the source.
- CLI: a driver is a Cargo feature of `kiseri-cli` and the URL scheme picks it (`kiseri-cli/Cargo.toml`: `postgres`, `sqlite`; `url.rs:8`). A `turso` feature would add about 17 MB to the stripped binary (the stripped 148-statement battery is 17.4 MB with `default-features = false`; it contains a little code of its own; archive size not measured), and a `turso:<path>` scheme. `database.rs:124` refuses to delete a file that is not a SQLite database by reading the header; a Turso file passes (`SQLite format 3\0`), an encrypted one does not (`Turso\0\3`). Whether to ship it in the default CLI is the owner's call (D2, R1).

## 7. Encryption, sync

| Feature | Facts | v0.2.0? |
| --- | --- | --- |
| Encryption at rest | `Builder::experimental_encryption(true).with_encryption(EncryptionOpts { cipher, hexkey })` (`lib.rs:212-220`); the code is always compiled in (`turso` depends on `turso_sdk_kit` with `encryption` and `pure-rust-crypto` fixed, `Cargo.toml`). Ciphers: `aegis256`, `aegis256x2`, `aegis128l`, `aegis128x2`, `aegis128x4`, `aes256gcm`, `aes128gcm` (docs). Run: with the key a table reads back; no plaintext in the file; opening without a key gives `NotAdb("file is not a database")`, a wrong key `Error("Decryption failed for page=1")` at `build()`. Docs call it experimental; header not encrypted; no key rotation, no encrypting an existing file, keys never stored. Overhead about 6% reads and 14% writes with AEGIS-256 (docs, not measured). | Not in v0.2.0. A later `TursoDriver::builder(path).encryption(cipher, hexkey)` is cheap (the code is in the default graph) but it is public API on an experimental upstream flag and the key must not reach logs or `mask_url`. |
| Sync (`sync` feature) | `turso::sync::Builder::new_remote(path).with_remote_url(..).with_auth_token(..).build()`; `Database::{push, pull, checkpoint, stats, connect}` (`sync.rs:154-620`). The local file stays the database; `push` sends logical statements (last push wins), `pull` fetches and returns whether anything changed. Needs a Turso Cloud database or a local sync server (`tursodb --sync-server`), tokio and hyper/rustls (`sync` = `dep:tokio`, `dep:hyper`, ...). Beta in the feature-status page; several open flaky-test issues in `sync::tests` (#12702, #11792, #12993); open correctness issues (#10168, #10178). It does not run SQL on a remote server. | No. It needs tokio, contradicting the runtime-neutral crate; it is a replication product, not a driver mode; the remote-SQL need is DR-8 (`kiseri-libsql`). |
| Multi-process WAL | `experimental_multiprocess_wal(true)`, experimental, 64-bit Unix only, no `:memory:` | No |

## 8. Maturity and the pin

| Item | Facts |
| --- | --- |
| Project | `tursodatabase/turso`, MIT, 25.6k stars, pushed 2026-12-18; crate created 2025-07-01, 2.18M downloads, 1.24M in the last 90 days (crates.io API). `rust-drivers.md` quotes "not yet 1.0"; the GitHub API reports 2227 open issues and pull requests together (2026-12-18). |
| Cadence | `0.8.0` 2026-09-29, `0.8.1` same day, `0.8.2` 10-06, `0.8.3` 10-12, `0.8.4` 11-20. The 0.9 line: `0.9.0-pre.1` 10-15 ... `pre.10` 12-14 (ten pre-releases in about nine weeks, days to two weeks apart; `v0.9.0-pre.10` tag `36c1f3e`). `0.8.x` receives cherry-picked fixes (the 0.8.4 notes list five), `0.9.0-pre.N` is `main`. No date for 0.9.0 final or 1.0 found. `CHANGELOG.md` at the tag stops at 0.8.0, so changes are in release notes and commits. |
| Breaking changes seen | Between 0.8.4 and pre.10: `Error::Mismatch` added; `experimental_generated_columns` became a no-op (as `experimental_triggers` and `experimental_strict` before it); `Execute` drains rows; `interrupt`, `set_query_timeout`, `set_progress_handler` added; `with_encryption` types stable. |
| Pin | `turso = { version = "=0.9.0-pre.10", default-features = false }`: cargo does not choose a pre-release for `^0.9`, and `0.9.0-pre.N` has changed public API between numbers. Moving the pin is a one-line change plus a conformance run. A published `kiseri-turso` with an `=` pre-release dependency forces every user of both crates onto that exact version; releasing before `0.9.0` is final trades that for the interrupt API. |
| Risk | Open correctness bugs in the engine are many (differential fuzzer failures filed daily, e.g. #13907, #13918, #13924; MVCC #12714; io_uring #12526, #9328, #12665). Data written by it reads in SQLite while in WAL mode (verified), but the engine is not SQLite. Treat as beta and say so in the crate docs (the stub README already does). |

## Mapping onto Kiseri's driver contract

Same architecture as `kiseri-sqlite` (`driver.rs`, `worker.rs`, `error.rs`), so the table says what differs.

| Kiseri | `turso` 0.9.0-pre.10 | Notes |
| --- | --- | --- |
| `Driver::acquire_connection` | gate on one worker, `Error::ConnectionBusy` after a timeout | Same as SQLite. `Database` allows many connections; v0.2.0 holds one. |
| `Driver::release_connection` / drop | drop the value; queue `rollback` when `in_transaction` | `Connection::is_autocommit()` (`connection.rs:495`) replaces `rusqlite`'s. |
| `DatabaseConnection::execute_query` | worker: `prepare` (or `prepare_cached`), `column_count() == 0` then `execute`, else `query` and `rows.next()` | `block_on` of a park/unpark `Waker` on the worker; no runtime. |
| `stream_query` | worker pumps `Rows::next` into the bounded channel | Streaming per row; passes the stream cases. |
| `QueryResult.num_affected_rows` | `Statement::execute` return value | `n_change` per statement. |
| `QueryResult.insert_id` | `Connection::last_insert_rowid()` | Per connection; `Profile.reports_insert_id: true`. |
| Value binding | `turso::Value::{Null, Integer, Real, Text, Blob}`; bool as 0/1, JSON text, UUID 16-byte blob, dates ISO text | Unchanged from `kiseri-sqlite`; features `json`, `uuid`, `jiff` forward to `kiseri`. |
| Value decode | `row.get_value(i)` to `Value::{Null, I64, F64, Text, Bytes}` | Text is always valid UTF-8, no `Decode` error to raise. |
| `begin_transaction(settings)` | `begin` | `isolation_level` and `access_mode` ignored, as SQLite; see open question 3. |
| `commit_transaction` | `commit`; a failure that says the write was abandoned becomes `TransactionAborted` | Needs the message match (section 3). |
| `rollback_transaction` | `rollback` | A rollback that fails because no transaction is active is the same end, as in `driver.rs:450-457`. |
| `before_query` | default | Nothing to prepare. |
| `abort_query` | repeat `Connection::interrupt()` on a clone every 5 ms until the worker reports the command done | Same loop as `driver.rs:463-490`; exits when the worker is gone. |
| `transaction_ended` | `in_transaction && autocommit` after the command | Same as `driver.rs:492-494`. |
| `DatabaseError` | message-prefix kind, `table()` and `constraint()` from the message, code from the variant | Section 4. |
| Cancel strategy default | `CancelQuery` | `KillSession` behaves as `CancelQuery`, as on SQLite. |

Suggested public surface (ask-first, not decided): `TursoDriver::open(path).await`, `TursoDriver::in_memory().await` (the engine's `build` is async; the throwaway used a sync `block_on`), `acquire_timeout(Duration)`, features `json`, `uuid`, `jiff`, a `TursoDialect` or `SqliteDialect::new(driver)` re-use.

## 9. Features and stability (pre.10, checked 2026-12-18)

Sources: `turso-0.9.0-pre.10/{Cargo.toml,src/lib.rs,src/sync.rs}`; docs.turso.tech via `llms.txt` (feature-status, experimental-features, encryption, vector, fts, cdc, extensions, sync pages); probes under `probe/src/bin/{battery2,battery3,flags,enc2}.rs`, `fts-probe/`, `sync-probe/`.

### 9.1 Cargo features (`turso` pre.10)

| feature | what it does | in nodef build? | cost |
|---|---|---|---|
| `default` | `mimalloc`, `fts`, `simd`, `tls-aws-lc` | no | 300 crates, C/C++ (mimalloc, simsimd), +6 MB |
| `fts` | Tantivy full-text index (`turso_sdk_kit/fts`) | no | 297 crates, 26.4 MB binary, builds with no C |
| `sync` | `turso::sync` (see 9.4); needs a TLS feature | no | tokio, hyper, hyper-rustls, rustls, rustls-native-certs |
| `tls-ring` / `tls-aws-lc` | TLS provider for `sync`; one must be on, else `compile_error!` at `sync.rs:29` | no | ring (C asm) vs aws-lc-sys 0.48 (C, cmake-free here) |
| `mimalloc` | installs a global allocator from a library crate (`lib.rs:35-37`) | no | do not enable in a library |
| `simd` | simsimd (C++) for vector distance | no | C++ compiler |
| `pure-rust-crypto`, `stacker`, `io_memory_yield`, `test_helper` | tuning/test | no | none relevant |

Always on (no gate): encryption (`turso_sdk_kit` builds with `encryption` + `pure-rust-crypto`), json, uuid, time, generate_series, percentile, autovacuum code, window functions, MVCC.

### 9.2 Builder switches (`lib.rs:171-335`)

`experimental_encryption` + `with_encryption(EncryptionOpts{cipher, hexkey})`, `experimental_attach`, `experimental_index_method`, `experimental_materialized_views`, `experimental_vacuum`, `experimental_autovacuum`, `experimental_multiprocess_wal`, `experimental_without_rowid`, `experimental_mvcc_passive_checkpoint`, `read_only`, `with_io(IoBackend)`, `with_io_impl`. No-ops kept for compatibility: `experimental_triggers`, `experimental_strict`, `experimental_generated_columns`. **`experimental_custom_types(true)` now makes `build()` fail**: `Error("the custom types flag is no longer supported: custom types were removed from SQLite mode. Remove the flag")` (flags probe). Never set it.

### 9.3 Stability as Turso states it, and what Kiseri needs

Turso's own labels: feature-status page ("Production ready", "Beta", "Experimental") and the experimental-features page ("stable enough for testing", "API may change"). Quotes are from those pages, fetched 2026-12-18.

| feature | Turso's stated stability | evidence | proposed Kiseri surface | testable in CI without Cloud |
|---|---|---|---|---|
| Embedded database, SQL core (CRUD, indexes, joins, CTE, JSON, triggers, strict, generated virtual) | Production ready ("Turso Database (embedded)"; indexes since 0.4.0) | feature-status page; battery2 189 stmts, 155 ok, the rest are errors SQLite also gives or listed in 9.6 | nothing (builder + `sql::raw`) | yes, `:memory:` and temp file |
| Window functions | Production ready since 0.8.0 | feature-status; battery2: `FILTER`, `EXCLUDE`, `GROUPS`, `cume_dist`, `nth_value` all ran | nothing | yes |
| MVCC / `BEGIN CONCURRENT` | Production ready since 0.8.0 | feature-status; probe `mvccfile`: after `PRAGMA journal_mode='mvcc'` disjoint concurrent writes both commit, same-row gives `Error("Write-write conflict")` at once; `TransactionBehavior::Concurrent` at `transaction.rs:10-31` | `TursoDriver` option only: a `TransactionSettings`-level or driver-level way to emit `begin concurrent`; the pragma is plain SQL. Core change needed only if concurrent begin should be a first-class isolation setting (new public API in `kiseri`) | yes, needs a file DB (MVCC file unreadable by stock sqlite3: "file is not a database (26)") |
| Encryption at rest | Experimental ("encryption at rest"); flag `experimental_encryption` | feature-status + encryption page; enc2 probe | `TursoDriver` builder option `encryption(cipher, key)` (see 9.5). No `kiseri` core change | yes, local file |
| Sync to Turso Cloud / local server | Beta ("Turso Sync"); partial sync is `partialSyncExperimental` | feature-status; sync pages carry no label | `kiseri-turso` Cargo feature `sync` + a separate `TursoSyncDatabase` handle exposing `push/pull/checkpoint/stats` that yields a `TursoDriver`; not on `Driver` | yes against `tursodb --sync-server` (9.4), not against Cloud |
| Recursive CTE | Beta on feature-status page; works in code since 0.8.x | battery: `with recursive` ok on pre.10 and 0.8.4 | nothing | yes |
| CDC (`PRAGMA capture_data_changes_conn`) | Beta | feature-status; battery3: `turso_cdc` rows appear, `'off'` accepted | nothing (pure SQL / `sql::raw`); optional docs recipe | yes |
| Vector functions (`vector32/64/8/1bit/sparse`, `vector_distance_cos/l2/dot/jaccard`, `vector_extract/concat/slice`) | listed as "Turso Extension" on vector page; linear scan only; sparse index "experimental" | battery3 all ran in nodef; KNN by `order by vector_distance_cos(...) limit k` works | nothing in core; optional typed fn helpers are a new public API, skip for v0.2.0 | yes |
| Full-text search (`create index … using fts`, `fts_match`, `fts_score`, `fts_highlight`, `(a,b) match 'q'`) | Experimental ("full-text search"); flag `experimental_index_method` | feature-status; fts-probe ran 11/11 with `features=["fts"]` | `kiseri-turso` Cargo feature `fts` forwarding to `turso/fts` + builder `index_method(true)`; DDL `using fts` is not emitted by the compiler (the SQLite compiler has `using` only for Postgres-style index method, so `sql::raw`); a `using` on `CreateIndex` for SQLite would be a compiler change | yes |
| Attach | Experimental (`experimental_attach`) | flags probe: attach, create, insert, join, detach all ok | `TursoDriver` builder option only; `ATTACH` is `sql::raw` | yes |
| Materialized views | Experimental (`views`) | flags probe: create/select/incremental update ok | builder option only; `sql::raw` | yes |
| `WITHOUT ROWID` | Experimental; effectively insert-only | flags probe: insert and select ok; update/delete: "UPDATE of WITHOUT ROWID tables is not supported"; upsert on its pk fails | nothing; do not expose | yes |
| `VACUUM` / autovacuum | Experimental | flags: `vacuum into` ok; `vacuum` on `:memory:` "cannot VACUUM an in-memory database" | builder options only; `sql::raw` | yes |
| Multi-process WAL, mvcc passive checkpoint | Experimental | experimental-features page; not probed | none | not probed |
| Custom types | flag removed in pre.10 | flags probe, error above | nothing | n/a |
| Extensions (`load_extension`) | Extensions page lists uuid, regexp, vector, time, FTS, CSV, percentile, crypto, fuzzy, ipaddr, generate_series | battery3: built in nodef are uuid4/uuid7, `regexp` only, `time_*`, vector, `median/percentile`, `generate_series`; `regexp_like`, `fuzzy_*`, `ipfamily`, `crypto_*`, `csv`, `fts5`, `carray` all "no such function/module"; `load_extension` = "runtime extension loading is disabled" | nothing | yes |
| Custom scalar functions (UDF) from Rust | no public API in `turso` (grep of `lib.rs`, `connection.rs`) | not found | nothing | n/a |
| Read-only open, IO backend | not labelled | `read_only` probe: write gives `Readonly("database is readonly")` | builder option `read_only` (trivial) | yes |

### 9.4 Sync (pre.10 client, pre.9 `tursodb` as local server)

- Feature: `sync` plus one of `tls-ring` / `tls-aws-lc`. `sync` alone fails with `compile_error!` ("the `sync` feature needs a TLS crypto provider", `sync.rs:29`). `default-features = false` is fine as long as a TLS feature is named.
- Cost, `["sync","tls-ring"]` nodef: 278 unique normal crates (nodef: 209), tokio 1.54.2, hyper 1.13.1, rustls 0.23.49, ring 0.17.14, rustls-native-certs 0.8.5, no reqwest, no cc in the normal graph. `tls-aws-lc`: 278 crates, adds aws-lc-sys 0.48.0 (C), 29.0 MB vs 27.4 MB release binary on macOS arm64.
- `cargo audit` (advisory DB 1659 entries, `sync-probe/Cargo.lock`, 301 crates): 0 vulnerabilities, 1 warning: `chrono 0.4.46` unmaintained (RUSTSEC-2026-0543). chrono comes from `turso_core`, so the nodef build carries it too.
- Rust 1.89: `rust-version` is not declared, so the resolver picks `roaring 0.11.5` (needs 1.90) and fails; `cargo update roaring --precise 0.11.3` then builds (`sync-189/`, ok). Kiseri's own lockfile needs the same pin until Turso raises its floor or declares one.
- zigbuild glibc 2.17: `["sync","tls-ring"]` builds x86_64 (53 s) and aarch64 (34 s); `["sync","tls-aws-lc"]` builds x86_64 (2 m 56 s). aarch64 binary ran in `centos:7` (the connect-refused path executes; TLS handshake itself untested). x86_64 and aws-lc aarch64 not run.
- API (`sync.rs`): `turso::sync::Builder::new_remote(path).with_remote_url(url).with_auth_token(..)/with_auth_token_fn(..).bootstrap_if_empty(bool).with_long_poll_timeout(..).with_remote_encryption(..)/with_local_encryption_key(..)/with_remote_encryption_key(..).with_partial_sync_opts_experimental(..).build().await`, then `Database::{connect().await, push().await -> Result<()>, pull().await -> Result<bool>, checkpoint().await, stats().await}`. `pull` returns whether anything was applied.
- Local server: the official `tursodb` 0.9.0-pre.9 release binary (sha256 and `gh attestation verify` ok), `tursodb server.db --sync-server 127.0.0.1:18080`, no token, loopback only, killed afterwards. The docs page describes it as "the same sync protocol as Turso Cloud".
- Run (`sync-probe`, no tokio runtime of ours, park-based `block_on`): A create+insert, `push` ok; B bootstraps and already sees the row, `pull` returns `false`; both update the same row, A pushes then B pushes, both pull: A and B end with `from B`. Last push wins, matching the conflict-resolution page. `checkpoint()` ok (WAL 45 KB to 0), a second `pull` returns `false`. Connect refused gives `build()` error `Error("sync engine operation failed: database sync engine error: http request failed: client error (Connect)")`. The server logged `Batch step 0 failed: no such table: turso_sync_last_change_id` once; the client was unaffected.
- The sync engine runs its own IO worker with a tokio current-thread runtime on a thread (`sync.rs:797-818`), so a caller without tokio works for push/pull. `pull`/`checkpoint` retry on `Busy` with `tokio::time::sleep`; that path was not hit and may need a tokio context.
- Pre.9 server vs pre.10 client worked; a pre.10 server was not available (no release binary for it).

### 9.5 Encryption (minimal test: `probe/src/bin/enc.rs`, `enc2.rs`; no feature needed in nodef)

```rust
Builder::new_local(path)
    .experimental_encryption(true)
    .with_encryption(EncryptionOpts { cipher: "aegis256".into(), hexkey: key_hex })
    .build().await?
```

- Ciphers from `storage/encryption.rs:431-438`: `aegis128l`, `aegis128x2`, `aegis128x4`, `aegis256`, `aegis256x2`, `aegis256x4`, `aes128gcm`, `aes256gcm`; aliases with `-` or `_` (`aegis-256`), and upper-case `AEGIS256` opened. All eight created, closed, reopened and read back; no plaintext in the file.
- Key: hex string; 32 hex chars for the 128-bit ciphers, 64 for the 256-bit ones; upper-case hex fine. Header on disk is `Turso\0\3`. No KDF, no passphrase, no rekey, an existing plain DB cannot be encrypted (docs).
- Errors, all at `build()` and all `Error(String)`: unknown cipher `Unknown cipher name: chacha20`; wrong length `Invalid key size for Aegis256: expected 32 bytes, got 16`; non-hex `Invalid hex string: Invalid character 'z' at position 0`; odd length `Invalid hex string: Odd number of digits`; empty `Hex string must decode to exactly 16 or 32 bytes, got 0`; no flag `encryption is experimental and must be explicitly enabled through experimental features list`; wrong cipher on an existing file `encryption cipher does not match the database reserved bytes`; wrong key `Decryption failed for page=1`; open with no key `NotAdb("file is not a database")`. A wrong key therefore fails on open, never on first read.
- `:memory:` + encryption builds. `PRAGMA cipher` returns the name, `PRAGMA hexkey` returns "encryption key is set for this session" (the key is not echoed).
- Proposed surface: `TursoDriver::builder().encryption(Cipher, key)`; map every error above to a `ConfigError`-style open error, not a query error. Never log the key. New `kiseri-turso` public type `TursoCipher` (or a `&str` check). Nothing in `kiseri` core.

### 9.6 Smallest surface per stable feature, summary

- Nothing needed: SQL core, windows, recursive CTE, CDC, vector, attach, mat. views, vacuum (all pure SQL through the builder or `sql::raw`; the driver only needs the flag).
- Builder options on `TursoDriver`: `encryption`, `read_only`, `experimental_attach`, and the other flags as one `experimental(Experimental::…)` set (one pick, not eight methods).
- Cargo features on `kiseri-turso`: `sync` (forces a TLS pick), `fts`.
- New public API in `kiseri` core: none required. Candidates the owner may want: first-class `BEGIN CONCURRENT` through `TransactionSettings`; `CREATE INDEX … USING fts` for the SQLite compiler.

## 10. COMPAT.md (main, d2823a94e, 2026-12-18; file last changed 3d2b833cf, 2026-12-08)

Read in full (1196 lines), compared with the 0.8.4 / pre.10 copies (`up/COMPAT-084.md`, `up/COMPAT-pre10.md`; main is byte-identical to pre.10). Runs: `battery-pre10.log` (148 stmts), `battery2-pre10.log` (189), `battery3`, `flags`, conformance (113/113, `conf-run1.log`). "pre.10" below means the behaviour measured there.

### 10.1 Area by area

| area | COMPAT.md claims | pre.10 measured | verdict |
|---|---|---|---|
| Statements: SELECT/INSERT/UPDATE/DELETE, `RETURNING`, `INSERT … DEFAULT VALUES`, `INSERT OR …`, `UPDATE … FROM` | all supported | all ok (returning on insert/update/delete/cte/upsert, expressions and aliases) | agree |
| WITH / CTE | supported incl. RECURSIVE on main; 0.8.4 copy says RECURSIVE not supported | recursive, materialized, not materialized, column lists, CTE in insert/update/delete/subquery all ok on pre.10 and recursive on 0.8.4 | main agrees; 0.8.4 copy was stale |
| Window functions | partial: no `percent_rank`, `cume_dist`, `ntile`, `lag`, `lead`, custom frames | all of those ran; `FILTER … OVER`, `EXCLUDE CURRENT ROW`, `GROUPS` frame, `nth_value` ok | COMPAT lags (0.8.0 changelog adds frames) |
| Aggregate `FILTER (WHERE …)` | unsupported | ok (`count(*) filter (where …)`) | COMPAT lags |
| `%` operator | unsupported | `10 % 3, -7 % 3, 7.5 % 2` = `1,-1,1` | COMPAT lags |
| `!<` / `!>` | not listed | parse error (SQLite also rejects) | n/a |
| Upsert | supported | `do nothing`, `do update … where`, multiple `on conflict`, partial-index target ok; `excluded` ok | agree |
| `INSERT OR REPLACE/IGNORE/ABORT` | supported | ok; abort gives `UNIQUE constraint failed: spell.id` | agree |
| Joins | all except as noted (full/right outer) | full/right outer ran on pre.10; 0.8.4 differs for full join without equality | main ok; 0.8.4 differs |
| Row values | `(x,y) = (SELECT …)` unsupported | `(1,2) = (select 1,2)` returned 1; `(1,2) in ((1,2),(3,4))` ok | COMPAT lags |
| `COLLATE` | custom unsupported; unknown collation silently default | unknown collation errors `no such collation sequence: nosuchcollation` (as SQLite); `rtrim`/`nocase` ok | COMPAT stale |
| `MATCH` | unsupported (`(NOT) MATCH`) | `'a' match 'a'` gives "MATCH requires the 'fts' feature"; with `fts` feature `(name, body) match 'light'` works | COMPAT lags, and the FTS table in COMPAT lists MATCH as supported (internal contradiction) |
| Transactions: BEGIN/COMMIT/ROLLBACK/END, DEFERRED/IMMEDIATE/EXCLUSIVE | supported; `BEGIN CONCURRENT` supported | ok; concurrent ok after mvcc pragma | agree |
| Same-connection write rule | a second write, SAVEPOINT, RELEASE, ROLLBACK TO return `SQLITE_BUSY` while a write statement is active | writes confirmed Busy during an open `insert … returning` stream; savepoints not re-run | agree for writes; savepoint part not verified |
| Savepoints | supported | nested savepoint, rollback to, release ok; `release nosuch` errors `no such savepoint: nosuch` | agree |
| DDL in transactions | supported | create/drop index and create table rolled back correctly | agree |
| `ALTER TABLE` | RENAME TO, RENAME COLUMN, ADD COLUMN, DROP COLUMN supported | all four ok; rename table updates fk targets; ADD COLUMN restrictions equal SQLite (no pk, no unique, not null needs default, non-constant default, stored column) | agree. Kiseri emits `alter column` / `set default` / `drop default` / `set not null`: SQLite does not have them either, the SQLite compiler refuses |
| Indexes | supported; partial and expression indexes | desc + collate, partial unique with `lower(...)`, `INDEXED BY`, `NOT INDEXED`, `REINDEX name` ok; index on view refused (`views may not be indexed`, as SQLite) | agree |
| Views | `CREATE VIEW IF NOT EXISTS` partial: "Not idempotent, second create errors" | second `create view if not exists` returns ok and keeps the first body; plain second `create view` errors `view vw already exists`; view with column list ok; `drop view if exists` ok; `INSERT` into a view reports `no such table: v4` (SQLite: "cannot modify v4 because it is a view") | COMPAT lags; message differs |
| Triggers | supported, `INSTEAD OF` unsupported | before/after, `UPDATE OF`, `WHEN`, `FOR EACH ROW`, temp, recursive-insert trigger ok; `INSTEAD OF` errors `INSTEAD OF triggers are not supported yet` | agree |
| Generated columns | partial, VIRTUAL only | virtual: create, insert, select, `alter add column … virtual`, index on it ok; `STORED` create not retested, `alter add … stored` errors `cannot add a STORED column` (as SQLite); direct insert into it errors (as SQLite); `pragma table_xinfo` hidden = 2, `table_info` omits it | agree |
| `STRICT` | supported | `strict` ok; text into integer errors `cannot store TEXT value in integer column st.a`; `varchar` errors `unknown datatype`; `any` ok | agree |
| `WITHOUT ROWID` | partial, experimental | needs `experimental_without_rowid(true)` ("WITHOUT ROWID tables are an experimental feature. Enable with --experimental-without-rowid flag"); update/delete unsupported; upsert on its pk fails | agree |
| `ATTACH` | experimental | needs `experimental_attach(true)` (error text names the flag); then works | agree |
| `VACUUM` | partial: `INTO` works, in-place experimental | `vacuum into ':memory:'` and `vacuum into '/dev/null'` ok; plain `vacuum` on `:memory:` errors; needs `experimental_vacuum(true)` | agree. A `vacuum into '<path>'` writes the file (my `/tmp/should-not-write.db`, removed) |
| `AUTOINCREMENT` | supported | `sqlite_sequence` row appears; stored `sqlite_master.sql` keeps the word `AUTOINCREMENT` (`CREATE TABLE ai (id integer PRIMARY KEY AUTOINCREMENT, x text)`), so Kiseri's `find_autoincrement` text scan still works | agree; but see 10.3 |
| Data types | affinity rules as SQLite; text must be UTF-8 | numeric affinity, boolean as 0/1, blob literals ok; integer overflow to real; invalid UTF-8 cast gives U+FFFD (`EFBFBD`); NUL inside text keeps length 1 for `length()` | agree |
| Date/time | all functions and modifiers | `datetime`, `strftime('%s')`, `julianday`, `timediff`, `unixepoch(.., 'subsec')`, `start of month`, `weekday` ok | agree |
| JSON | supported incl. `->`, `->>`, `json_each`, `json_tree` partial, `jsonb_*` | `json_extract` multi-path, `json_remove/patch/insert/replace/quote/pretty/error_position`, `json_group_object`, `json_each` with path, `json_tree`, `->> 1`, `jsonb_extract` ok; invalid JSON errors `malformed JSON` | agree |
| Scalar/math/aggregate functions | all supported except `load_extension(X,Y)`, `sqlite_compileoption_*`, `sqlite_offset`; `changes()` / `total_changes()` partial | `changes()` = 6 after a 6-row update; `total_changes()` rises, includes trigger writes (16 then 18); the three ❌ functions: "no such function" or "runtime extension loading is disabled" | agree |
| PRAGMAs | `table_info`, `table_xinfo`, `foreign_key_list`, `index_list`, `index_info`, `index_xinfo`, `table_list`, `foreign_keys`, `user_version`, `journal_mode` supported; `data_version`, `compile_options`, `optimize`, `recursive_triggers`, `secure_delete`, `read_uncommitted` and more unsupported; `synchronous` partial; `locking_mode` EXCLUSIVE only | the "unsupported" ones are accepted as no-ops that return no rows; `synchronous=extra` accepted; `locking_mode = normal` errors `locking_mode must be EXCLUSIVE`; `journal_mode = delete` silently returns `'wal'`; `query_only = on` errors (`= 1` works); `foreign_keys` defaults off | partial disagreement: COMPAT says unsupported, the run says accepted and ignored |
| Introspection tables | `sqlite_master`, `pragma_*` table-valued | works, but internal tables leak (10.3) | agree with COMPAT, problem for Kiseri |
| Extensions | uuid, regexp, vector, time, FTS, CSV, percentile, crypto, fuzzy, ipaddr, generate_series | see 9.3: only uuid, `regexp`, `time_*`, vector, percentile/median/stddev, `generate_series` in nodef | COMPAT overstates the default build |
| Journal modes | only WAL | `PRAGMA journal_mode = delete` returns `'wal'` and does not error | agree, silent |
| C API, opcodes, virtual-table internals | many partial/unsupported | not relevant to the Rust crate | skipped |

### 10.2 What Kiseri emits against this

Every statement the SQLite compiler emits (select, joins except lateral/full-outer-with-complex, set operations except `all` on intersect/except, `returning`, `on conflict … do nothing/update`, `with [recursive] [not] materialized`, `create/drop table [if (not) exists]`, `create [unique] index … where`, `alter table add/drop/rename`, `generated … stored` and `deferrable` in DDL) ran on pre.10 in the battery or the conformance suite (113/113). Gaps:

- `generated … stored` on `create table` was not re-run on pre.10 with a full create; the `alter … add column … stored` form is refused by both engines.
- Kiseri's `deferrable` DDL: `fk deferrable initially deferred` create ok; the deferred violation surfaces at `COMMIT` as `Constraint("FOREIGN KEY constraint failed")` (same as SQLite) and leaves the transaction open.
- `foreign_keys` is off by default (as SQLite); `kiseri-sqlite` does not set it either, the conformance seed runs `pragma foreign_keys = on` (`seed.rs:8`), so users of `kiseri-turso` face the same default.

### 10.3 Introspector and adapter problems found

1. **Internal tables leak into the introspector.** `sqlite_master` on pre.10 contains `__turso_internal_seq___turso_internal_autoincrement_<table>` for every `AUTOINCREMENT` table (probe battery3: `master all`), and with an FTS index `__turso_internal_fts_dir_<index>` plus the index `__turso_internal_fts_dir_<index>_key`; materialized views are expected to add `__turso_internal_dbsp_*` (constants at `turso_core/schema.rs:168-177`; not observed in `sqlite_master`). The SQLite introspector filter is `name not like 'sqlite\_%' escape '\'`, so `Introspect` lists them as user tables and `pragma_table_info` returns their `value` column. Fix in the `kiseri-turso` dialect: add `and name not like '\_\_turso\_internal\_%' escape '\'` (a Turso-specific introspector, or a `Dialect::introspector` that wraps the SQLite one). The conformance case `introspection_lists_tables_views_and_columns` has no autoincrement table, which is why 113/113 did not show it.
2. `sqlite_master.sql` is re-rendered by Turso (upper-case `CREATE TABLE`, `PRIMARY KEY`, `AUTOINCREMENT`; declared types lower-case stay as written but `pragma_table_info.type` comes back upper-cased: `INTEGER`, `TEXT`). The introspector parses `autoincrement` case-insensitively, fine; any consumer comparing declared types by case will differ from SQLite.
3. `pragma_table_info` omits generated columns in both engines; `table_xinfo` shows them with `hidden = 2`.

### 10.4 COMPAT items a user can hit through `sql::raw`, for the docs "known limits" list

Not emitted by Kiseri today; each verified or taken from COMPAT as marked.

- `CREATE TRIGGER … INSTEAD OF` is rejected (verified: "INSTEAD OF triggers are not supported yet").
- `WITHOUT ROWID`: needs `experimental_without_rowid`, then insert and select only; `UPDATE`/`DELETE` error (verified).
- `ATTACH`, in-place `VACUUM`, `auto_vacuum`, materialized views: need their experimental flag (verified); `vacuum` on `:memory:` errors (verified).
- A second statement after a first one in one string is silently dropped by `prepare` (verified; `execute_batch` is the batch path). The `kiseri-turso` driver must reject it itself.
- A write statement while another write statement is still stepping on the same connection returns `Busy` (verified for writes; COMPAT lists SAVEPOINT/RELEASE/ROLLBACK TO too, not verified).
- A failed statement leaves the transaction open; an interrupt inside a transaction poisons the later `COMMIT` ("cannot commit - an unfinished write statement was abandoned") (verified).
- `journal_mode` other than WAL is ignored silently; `locking_mode` other than `EXCLUSIVE` errors; `query_only = on` errors (use `1`); `data_version`, `compile_options`, `optimize` and similar return no rows (verified).
- `load_extension` is disabled; SQLite loadable extensions and FTS3/4/5, `csv`, `carray`, `sqlite_dbpage`, `regexp_like`/`regexp_replace`, `fuzzy_*`, `ipfamily`, `crypto_*` do not exist in the nodef build (verified: "no such function/module").
- Custom `COLLATE` functions and `collation_list` beyond `BINARY`/`NOCASE`/`RTRIM` (COMPAT; `collation_list` verified).
- `INSERT` into a view gives `no such table: <view>`; SQLite says "cannot modify <view> because it is a view" (verified).
- `foreign_keys` default off; MVCC databases cannot be opened by stock `sqlite3` (verified).
- Text must be valid UTF-8; invalid bytes become U+FFFD (verified via cast).
- FTS: no read-your-writes inside a transaction, needs `OPTIMIZE INDEX`, no snippet (docs; the autocommit insert-then-match was verified, the in-transaction case was not).
- `STRICT` rejects non-listed type names (`varchar`) as SQLite does (verified).

## Open design questions

Answered 2026-12-18: the owner's picks are in plan-00017 (T1 to T12, P1 to P5) and recorded in `architecture.md` D75; the blocks below are the question as asked, not open.

Unclear: which `turso` version to depend on. A wrong pick means a pre-release pin on a published crate, or a driver without cancellation.

1. `=0.9.0-pre.10` now, `default-features = false`: gets `interrupt`, builds on 1.89 and 1.100, the suite passes; published crate carries an exact pre-release pin. [recommended: only version with the cancel API]
2. Wait for `0.9.0` final before publishing `kiseri-turso`: a normal caret range, v0.2.0 may slip.
3. `=0.8.4`: stable, but no `interrupt` in `turso::Connection`, no way to stop a long statement, and the default build is broken; not viable.

Unclear: how the driver runs statements. A wrong pick means the cancellation cases cannot pass or a rewrite later.

1. One worker thread per connection, `block_on` inside it, interrupt-based cancel (the `kiseri-sqlite` design). [recommended: the only one that passes `a_dropped_long_query_is_interrupted`; reuses the suite and the reviewed code]
2. Run inline on the caller's task (`.await` the engine): simplest, no thread; an endless statement blocks the executor thread and cannot be cancelled by dropping the future.
3. Inline plus `set_query_timeout` per query: bounded, but not Kiseri's `CancelStrategy` contract.

Unclear: where the worker plumbing lives (`channel.rs` 189 lines, `oneshot.rs` 153, the gate and timer in `driver.rs`, all private to `kiseri-sqlite`). A wrong pick means two copies that drift, or new public API in core.

1. Copy the files into `kiseri-turso` (about 700 lines): no new public item, duplicates review.
2. Move them into `kiseri` as a public module both drivers use: one copy, but a new `pub` surface and a K-row. [recommended: only if `kiseri-libsql` or a third driver will need the same; otherwise 1]
3. Make `kiseri-turso` depend on `kiseri-sqlite` internals: breaks "driver depends on `kiseri` only" (`crates/AGENTS.md`).

Unclear: what `DatabaseError::code()` returns, and how `Profile` expresses it. A wrong pick means users matching on codes get SQLite-looking codes that Turso never sent, or a harness change.

1. Synthesize SQLite primary result codes from the variant (`"19"` for every constraint, `"1"` for `Error`, `"5"` for `Busy`) and set the profile fields to them; document that they are not extended codes. [recommended: smallest change; `kind()` is the real discriminator]
2. Return `None` and make `Profile.*_code` an `Option<&'static str>` (harness change, K-row).
3. Parse nothing, always `Other`: loses `kind()`.

Unclear: how `TransactionSettings` reaches Turso. A wrong pick means a public API that cannot be taken back.

1. Ignore both settings, as `kiseri-sqlite` does; plain `begin` only. [recommended for v0.2.0: MVCC is opt-in, per file, and changes the file format for other tools]
2. `IsolationLevel::Snapshot` starts `begin concurrent` (needs `journal_mode = mvcc`), other levels `begin`; the driver option to turn MVCC on is new API, and conflicts surface as `Error("Write-write conflict")` with no kind.
3. A driver-level `begin_mode` option.

Unclear: connection count. A wrong pick means the pool API changes after release.

1. One connection, as SQLite (`single_connection: true`); a second caller waits or gets `ConnectionBusy`. [recommended: matches Kysely's SQLite and the profile; the engine has one writer in default mode anyway]
2. A pool of N workers over one `Database` from day one: needed for MVCC to matter, with its own cases; the suite has a profile switch for a pool (`single_connection: false`), which the Postgres harness uses.

Unclear: how `kiseri-turso` exposes sync. The owner wants Turso Cloud sync in v0.2.0; `sync` pulls tokio, hyper and rustls and needs a TLS feature, which `kiseri-sqlite`/`kiseri-postgres` users do not carry today. A wrong pick means a runtime or TLS stack forced on every `kiseri-turso` user, or a public type that cannot be taken back.

1. Cargo feature `sync` on `kiseri-turso`, off by default, forwarding `turso/sync` + `turso/tls-ring`; a `TursoSync` handle (`push`, `pull`, `checkpoint`, `stats`) that builds a `TursoDriver` over the synced file. [recommended: ring needs no C toolchain beyond the existing asm, builds under zigbuild glibc 2.17 in 34 to 53 s; keeps the default build tokio-free]
2. Same, with a second feature `sync-aws-lc` for `tls-aws-lc` (FIPS-leaning, C, 3 minute zigbuild): adds a build matrix to maintain.
3. Leave sync out of v0.2.0 until `turso` 0.9.0 final: nothing public to take back, misses the owner's stated scope.

Unclear: how encryption is exposed. A wrong pick means a key type or cipher list on a public builder that Turso changes while the flag is still experimental.

1. `TursoDriverBuilder::encryption(cipher: &str, hexkey: &str)`, validated by the engine (all errors arrive at `build()`, see 9.5); the cipher stays a string so a new Turso cipher needs no release. [recommended]
2. A `TursoCipher` enum with eight variants: type-checked, breaks when Turso adds a cipher.
3. Defer until Turso drops the "experimental" label.

Unclear: which experimental switches `kiseri-turso` surfaces. A wrong pick means eight methods to maintain, or users stuck without `attach`.

1. One `experimental(Experimental::{Attach, Views, Vacuum, IndexMethod, ..})` method taking a set; `without_rowid`, `multiprocess_wal` and `custom_types` are left out (insert-only, unproven, removed). [recommended]
2. Only `attach` and `index_method` (the two a Kiseri user can use today), the rest through `raw builder` escape hatch.
3. None; `sql::raw` users get "experimental feature" errors with no way to enable them.

Unclear: the introspector. A wrong pick means `Introspect` lists Turso internals as user tables on autoincrement and FTS databases (10.3).

1. A Turso introspector in `kiseri-turso` that adds `and name not like '\_\_turso\_internal\_%' escape '\'` to the SQLite queries. [recommended: needs the dialect to expose the filter; may touch a `pub` item in `kiseri`]
2. Add the filter to the shared SQLite introspector: one line, affects SQLite users harmlessly (no such table names), but changes shared SQL.
3. Document it only.

## Not verified

- Kysely itself: `TransactionSettings`/isolation handling and better-sqlite3's rejection of a second statement are as the repo documents them, not re-read from Kysely source at a commit.
- Windows and x86_64 macOS. Sync was built (macOS arm64, 1.89, zigbuild x86_64/aarch64, ring and aws-lc) and run only against the local `tursodb` 0.9.0-pre.9 server over plain http; never against Turso Cloud, never over TLS, never with auth tokens, partial sync, remote encryption, or a pre.10 server.
- The `tokio::time::sleep` retry in `pull`/`checkpoint` on `Busy` was not provoked; whether it needs a tokio context is unknown.
- The pre.9 sync server log line `no such table: turso_sync_last_change_id` was not investigated.
- Case-insensitive cipher name beyond the open succeeding (`AEGIS256`); the rest of that test hit my own file-name clash on a case-insensitive FS.
- Docs pages for CDC, FTS, vector, extensions carry no stability label; the table in 9.3 uses the feature-status page, not a claim per page.
- Linux runs were in Docker Desktop's VM (kernel 6.18); x86_64 only through emulation and only the battery; no file database on x86_64 Linux; upstream #9763 not reproduced. Not run: a kernel without `io_uring`.
- The throwaway driver is a single connection. Pools, several connections on one `Database` under the conformance suite, and MVCC under load are not tested beyond two connections by hand.
- The tail check has no trigger-aware path yet (a `create trigger` with a body would be rejected); the CLI seed trigger test was not run against it.
- Not run: `kiseri-cli`, the repo's `just test-*`, the `kiseri` integration tests against `turso`, `prepare_cached` in the driver (the throwaway used `prepare`), the default-features build under the suite (only built).
- Performance numbers are one release run each on one machine, in-memory; compile times may be helped by the machine's compile cache.
- Why docs.rs failed for `turso` is unread (0.8.4 build log not shown).
- `generator` 0.8.16 (rust-version 1.95) is in the graph only through `loom` under `--target all`; not in the host or Linux build of the normal graph checked here.

## Owner check

Answered 2026-12-18: see plan-00017 and `architecture.md` D75; items 5 and 6 landed as T10 (MSRV 1.90) and the D2 and `rust-drivers.md` amendments of that record. Item 7 (a real Turso Cloud sync check) stays with the owner, listed in plan-00017 Phase 12.

1. Pick the `turso` pin (question 1) and whether `kiseri-turso` may depend on a pre-release exact pin; it is a new dependency (`turso`, MIT, no tokio without `sync`, 209 crates, about 17 MB stripped), so it needs your approval under `rules.md`. `sync` adds tokio, hyper, hyper-rustls, rustls, ring (or aws-lc-sys), rustls-native-certs (278 crates) and needs the same approval.
2. Pick where the worker plumbing lives (question 3); core `pub` items are ask-first.
3. Decide `code()`/`Profile` handling (question 4) and `TransactionSettings` (question 5): both are public contract.
4. Decide sync, encryption, experimental switches and the introspector filter (the last four questions).
5. The 1.89 build needs `cargo update roaring --precise 0.11.3` (Turso declares no `rust-version`); decide whether Kiseri commits that lock pin or raises its own MSRV.
6. Update D2 (`turso =0.8.4`) and `rust-drivers.md` (Turso section) after the pick; they now say things the tree contradicts (`COMPAT.md` lag, pre.10, the pin).
7. A real Turso Cloud sync check (auth token, TLS) needs you; I did not use an account.
