---
status: considering
created: 2026-12-12T23:25:29+07:00
updated: 2026-12-15T15:00:00+07:00
summary: "The final audit of crates/ for plan-00002 (rust-verify-harden and security-review) found no medium or higher defect; three low findings were fixed in b3f3782, four more are resolved (a dead SQLite worker and integers in decode errors, plan-00007; the Postgres cleanup deadline, plan-00008 phase 4; the Postgres prepare round trip, plan-00011 phase 1), and one stays considering with a trigger: the SQLite copy of large values."
count: 8
---

# Leftovers of the query execution audit

Found by the final validation of plan-00002 (phase 11). Scope: `crates/kiseri`, `crates/kiseri-sqlite`, `crates/kiseri-postgres`, `crates/kiseri-macros`. Checked and sound: no `unsafe`, no `unwrap` or `expect` outside tests (the lock helpers recover from poison), `kiseri`, `kiseri-sqlite`, and `kiseri-macros` have no tokio in their normal dependency tree (`cargo tree -e normal`), a value always reaches SQL as a parameter, identifiers and savepoint names go through the dialect's quoting, the `tracing` event omits the error message, and deadpool's `ObjectId` is a monotonic counter per pool, so the cached backend pid of a replaced connection is never reused for another one. `cargo deny check advisories` is clean and no credential is committed beyond the documented test values.

## PostgresError printed the server's DETAIL

- status: resolved (2026-12-12, b3f3782)
  area: kiseri-postgres/error
  summary: `PostgresError` delegated `Display` and `source()` to `tokio-postgres`'s `DbError`, which prints `DETAIL` and `HINT`. For a unique, foreign key, or check violation the detail quotes the row's values (`Key (name)=(Gryffindor) already exists`), so `println!("{error}")` or an error-chain printer leaked bound parameters (CWE-209, low: the application decides whether it prints the error).
  resolution: `Display`, `Debug`, and `source()` print severity, code, and message only (`crates/kiseri-postgres/src/error.rs:37`); `db_error()` still returns the detail. Test: `constraint_violations_map_to_database_error_kinds` (`crates/kiseri-postgres/tests/postgres.rs`). The server's message can still quote a value it failed to parse (`invalid input syntax for type integer: "abc"`); that is recorded in `rust.md`.
  trigger: None — closed.

## A bind failure in kiseri-sqlite printed the parameter

- status: resolved (2026-12-12, b3f3782)
  area: kiseri-sqlite/worker
  summary: the wildcard arm of `worker::to_sql` formatted the whole `Value` with `{:?}` into the error, so a JSON, UUID, or date parameter appeared in the message when the driver's feature was off.
  resolution: the message names no value (`crates/kiseri-sqlite/src/worker.rs:47`).
  trigger: None — closed.

## acquire_timeout(Duration::MAX) panicked

- status: resolved (2026-12-12, b3f3782)
  area: kiseri-sqlite/driver
  summary: `Instant::now() + timeout` overflows for a very large timeout, so a caller who passes `Duration::MAX` for "no limit" panicked in the first query (reproduced with a scratch program).
  resolution: `deadline_after` falls back to thirty years (`crates/kiseri-sqlite/src/driver.rs:150`); test `the_largest_timeout_does_not_overflow`.
  trigger: None — closed.

## Postgres cleanup tasks have no deadline

- status: resolved (plan-00008 phase 4, `fix(postgres): give cleanup tasks a deadline`)
  area: kiseri-postgres/driver
  summary: `settle` and `abort` awaited the server with no timeout, so a connection that stalls (a dead network with no TCP reset) held one pooled client until the OS gave up, and a burst of dropped queries on a dead link could drain the pool; callers then got `ConnectionBusy` after five seconds. Not reproduced at the time; the test below reproduces the stall.
  resolution: `spawn_cleanup` races the whole cleanup task against `CLEANUP_DEADLINE` (30 s; 500 ms under `cfg(test)`) through `Runtime::sleep` (`crates/kiseri-postgres/src/driver.rs:239`), so tokio's `time` feature is not needed by the driver. On expiry the task is dropped and `Held` closes the client (`discard`), never returning it to the pool; the control connection of `signal_backend` is held the same way. Test: `a_stalled_cleanup_is_discarded_on_tokio` and `..._on_smol` (`crates/kiseri-postgres/src/driver/tests.rs`) put a TCP proxy between a pool of one and the server, open a transaction, stop the proxy forwarding, and drop the connection; the client is still held before the deadline, gone from the pool within it (deadline minus 100 ms to plus two seconds), and the next checkout is a fresh connection that answers a query. With the deadline removed both tests fail ("the stalled client was never discarded"). `just verify`, `just hack`, `just test-sqlite`, and `just test-pg` (three runs) green.
  trigger: None, closed.

## A dead SQLite worker keeps cancel threads spinning

- status: resolved (plan-00007 phase 3)
  area: kiseri-sqlite/driver
  summary: the cancel thread looped until `finished >= seq` or the driver was dropped. If the worker thread died (a panic inside `rusqlite`), `finished` never advanced and each aborted query left a thread that woke every 5 ms for as long as a driver clone lived. Nothing but `rusqlite` and kiseri's own code runs on the worker, so this needed a library bug. Read from the code, not reproduced outside the test.
  resolution: the worker thread sets `Inner::worker_gone` through a drop guard when it ends, a panic included, and the cancel loop stops on it (`crates/kiseri-sqlite/src/driver.rs:481`). Test: `a_cancel_thread_ends_when_the_worker_is_gone` (`crates/kiseri-sqlite/src/driver.rs:559`) kills the worker, aborts a query that never finished while a driver handle is alive, and waits for the cancel thread to free the gate; it fails (5 s timeout) with the new condition removed. `just verify` and `just test-sqlite` green.
  trigger: None, closed.

## The Postgres driver prepared every statement

- status: resolved (2026-12-15, plan-00011 phase 1)
  area: kiseri-postgres
  summary: Postgres prepared every statement before running it, a round trip per query, by the choice recorded in D46. plan-00007 phase 6 measured it at about 140 us of 290 us per query on localhost.
  resolution: each pooled connection keeps a bounded cache of prepared statements (`statement_cache_size`, 100 by default, `0` is off; D68), and a statement the schema outgrew is prepared again. The driver took 311.7 us per run of the repeated select before and 147 to 188 us after, against 131 to 137 us for a client that prepares once (the numbers are below).
  trigger: None, closed.

## SQLite copies large values

- status: considering (trigger: a workload that binds values of 1 MiB or more at a high rate)
  area: kiseri-sqlite
  summary: SQLite clones the SQL and every text or blob parameter to hand them to the worker thread (`crates/kiseri-sqlite/src/driver.rs:377`, `driver.rs:405`, `crates/kiseri-sqlite/src/worker.rs:29`), because the command is `'static` and the trait lends `&CompiledQuery`. No change was made; the copy only matters from 1 MiB up (see the measurements).
  plan: plan-00007 phase 6 measured both halves with `just bench` (`crates/kiseri-sqlite/tests/bench.rs`, `crates/kiseri-postgres/tests/bench.rs`); plan-00011 changed the Postgres half, and nothing was changed for the SQLite copy.
  measured: Apple M2 Pro (`arm64`), release profile (`cargo test --release`, no LTO), SQLite in memory, Postgres 18.7 in the `kiseri-pgsql-1` container on localhost; microseconds per run, three runs, typical value.

  | Case | Through the driver | Directly (`rusqlite`, or the client) | One clone of the parameter |
  | --- | --- | --- | --- |
  | SQLite, small text (16 B) | 3.4 | 0.16 | 0.02 |
  | SQLite, large text (1 MiB) | 50 to 54 | 17 | 17 |
  | SQLite, large blob (1 MiB) | 49 to 56 | 17 | 17 |
  | Postgres, one statement repeated | 285 to 296 | 116 to 126 (prepared once), 259 to 281 (prepared each run) | |

  reading: for a small value the driver costs 3.2 us over `rusqlite` and the clone is 0.02 us of that, so the copy is not the cost: the thread hop and the reply channel are. A 1 MiB text or blob adds about 33 us over `rusqlite`, and one clone of it takes 17 us, so about half of the driver's extra time on a large value is the copy. On Postgres the prepare round trip is about 140 us of 290 us per query on localhost, close to half, and the driver adds about 20 us (compile, pool) over the client that prepares each run; a cache that skips the prepare would roughly halve the latency of a repeated statement here and save one round trip anywhere.
  after: plan-00011 phase 1 added the bounded statement cache (D68) and re-ran `just bench` (same machine and container; the cache-off column is new): the driver took 311.7 us before and 147 to 188 us after, 296 to 310 us with `statement_cache_size(0)`, against 131 to 137 us for a client that prepares once and 292 to 320 us for one that prepares each run, so a repeated statement now costs about what a prepared client does.
  trigger: a workload that binds values of 1 MiB or more at a high rate (the SQLite copy is half of its overhead). Re-run `just bench` on the target machine first.

## Decode errors echo an integer

- status: resolved (plan-00007 phase 2)
  area: kiseri/row
  summary: `FromValue` for `bool` and the integer types named the integer it read, while every other decode message names only the variant (`kind`). The value comes from the caller's own database and the caller asked for it, so this was informational (low): an error that is logged would show, for example, a salary column read as `bool`.
  resolution: the messages are `expected bool, found integer` (from `mismatch`, as for every other type) and `the integer is out of range for i8` (`crates/kiseri/src/row.rs:194`, `row.rs:205`); no database value reaches an error text. Test: `integer_decode_errors_leave_the_number_out` (`crates/kiseri/src/row.rs:347`); the out-of-range tests in `row.rs` and `crates/kiseri/tests/execute.rs:297` match the new text; `just verify`, `just test-sqlite`, `just test-pg` green.
  trigger: None, closed.
