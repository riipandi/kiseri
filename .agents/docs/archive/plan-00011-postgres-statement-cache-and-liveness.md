---
status: done
created: 2026-12-15T12:00:00+07:00
updated: 2026-12-15T15:10:00+07:00
phases:
    - id: 1
      title: A bounded statement cache per connection
      status: done
      note: "2026-12-15T13:00:00+07:00: PooledClient owns a Cache<Statement> (statement_cache.rs, LRU by a use counter, evicted statements dropped outside the lock); PostgresDriverBuilder::statement_cache_size (100, 0 is off); run, open_rows, and open prepare through prepare_cached; a 0A000 at the bind evicts the entry, run retries once outside a transaction (PostgresConnection::in_transaction), inside one and in the two stream paths the error is returned (a retry in open would return a borrow of the client on one path and reuse it on the other, so PooledClient::split lets the failed bind evict while the transaction holds the client); a schema statement or raw SQL with no columns clears the connection's cache; tests: 5 unit tests of the cache order and bound, 7 against Postgres (repeated statement prepared once on tokio and smol, the cache never over its size, size 0 keeps nothing, a stale select * works again outside a transaction, fails a transaction once then works, a schema statement clears the cache); just bench driver 311.7 us before, 147 to 188 us after, 296 to 310 us with the cache off; D68, D46, D67, K73, rust.md, shape.md, issue-00002 numbers; just verify, hack, test-pg x3 (429 each) green"

    - id: 2
      title: TCP keepalive and user timeout from the connection string
      status: done
      note: "2026-12-15T13:40:00+07:00: socket2 0.6.7 (feature all, optional behind runtime-tokio and runtime-smol; verified against the locked source: SockRef::from(&impl AsFd) is safe, set_tcp_keepalive and with_interval need no feature, with_retries and set_tcp_user_timeout need all, set_tcp_user_timeout is Linux, Android, Fuchsia, Cygwin only); public TcpOptions (non_exhaustive, five getters, built only by the manager through the crate-private from_config, so there is no public constructor or Default) and the third argument of Runtime::connect_tcp; one private apply_tcp_options(SockRef, &TcpOptions) used by TokioRuntime (after the connect, replacing set_keepalive(true)) and SmolRuntime; platforms without an option skip it; tests: from-config parsing, a std socket read back through socket2 (idle, interval, retries, user timeout on Linux), keepalives=0 leaves the socket alone, the runtime checks pass the default options; just verify, hack, test-pg x3 (432 each) green; rules.md lists socket2, D68, rust.md, shape.md"

    - id: 3
      title: A health check for a connection that sat idle
      status: done
      note: "2026-12-15T14:10:00+07:00: Manager::recycle drops a closed client and sends simple_query(\"\") to one idle for at least health_check_after (30 s by default, PostgresDriverBuilder::health_check_after(Option<Duration>), None is off), raced against connect_limit() (builder connect_timeout, 5 s) through Runtime::sleep; idle time is deadpool 0.13.1 Metrics::last_used, which counts from the last checkout (verified in pool.rs try_recycle), so it only overstates idle time; the check is counted in Manager::creating so the wait timeout does not return ConnectionBusy during it; tests with the stalling proxy of driver/tests.rs on tokio and smol: a checkout after the idle time gets a fresh connection within the connect timeout, with None the dead connection is handed out and its query does not answer; rust-verify-harden pass (no guard across await, cache bounded, no new unwrap outside tests, no SQL or boundary change); just verify, hack, test-sqlite, test-pg x3 (436 each) green; D68, D67, K73, rust.md"

    - id: 4
      title: Docsite sync
      status: done
      note: "2026-12-15T14:40:00+07:00: the Postgres driver page (the two builder rows, a Prepared statements section with the cache, the 0A000 recovery and the numbers, an Idle and dead connections section with the connection string's TCP settings and the health check, and the Runtime::connect_tcp sketch with TcpOptions), limitations.md (the two Postgres gaps replaced by what remains: one failed query inside a transaction after a schema change, a dead idle link costs one timeout), four Postgres entries in Unreleased (All changes 95 to 99, checked by counting); the builder snippet and the custom Runtime snippet compiled and ran against the real database in a scratch crate under /tmp (deleted); rumdl check . and just docsite-build green"

    - id: 5
      title: Agent docs sync and ledger close
      status: done
      note: "2026-12-15T15:00:00+07:00: D68 (the cache, the 0A000 recovery, the TCP settings, the health check; updates D46 and D67) and the K73 extension landed with the phase that changed each, this phase checked them against the tree; issue-00002 split into a resolved Postgres prepare item with the before and after numbers and a considering SQLite copy item with its trigger (the issue stays open); issue-00007 resolved and moved to archive/; this plan moved to archive/; rust.md, shape.md, rules.md (socket2 approved), crates/AGENTS.md and the index updated"
    - id: 6
      title: Final validation
      status: done
      note: "2026-12-15T15:10:00+07:00: just verify, just hack (no warnings), and just test-sqlite (133 passed) green; just test-pg three times, 436 passed each; just bench Postgres, one repeated select: driver 145 to 150 us with the cache, 315 to 318 us with it off (311.7 us before the plan), a client that prepares once 136 to 138 us; a live CLI run against a scratch database made and dropped by the run (database:create, migration:run, migration:status, sql, database:drop --force)"
---

# Postgres statement cache and connection liveness

## Objective

Close the two open ledger items on the Postgres driver. issue-00002 ("Hot-path copies and a prepare round trip"): every query prepares its statement first, a round trip that is about half the time of a short query (plan-00007 phase 6 measured 140 µs of 290 µs on localhost). issue-00007: a pooled connection whose link died silently is handed out, and its first query hangs until the operating system gives up. The SQLite copy of large values (issue-00002's other half) stays out of scope.

## Current state (verified in the tree, 2026-12-15, `main` at `61d9aa6`)

- **Prepare per query.** `client.prepare(&query.sql)` runs before every statement: `run` (`crates/kiseri-postgres/src/driver.rs:464`), `open_rows` (`driver.rs:621`), and the streaming `open` on a `Transaction` (`driver.rs:688`). No explicit parameter types are passed, so one SQL text always prepares to the same statement. D46 records "prepares per query; a bounded cache is a later change".
- **The pooled client.** `PooledClient` (`crates/kiseri-postgres/src/pool.rs:214`) wraps `tokio_postgres::Client` and derefs to it; the pool is `deadpool::managed::Pool<Manager>`.
- **Recycle.** `Manager::recycle` (`pool.rs:488`) checks `is_closed()` only and sends nothing to the server.
- **Sockets.** `TokioRuntime::connect_addr` turns keepalive on at the system's idle time (`runtime/tokio_runtime.rs:58`); `SmolRuntime::connect_tcp` sets `nodelay` only (`runtime/smol_runtime.rs:127`). `Runtime::connect_tcp(host, port)` takes no socket settings, so `keepalives`, `keepalives_idle`, `keepalives_interval`, `keepalives_retries`, and `tcp_user_timeout` from the connection string are parsed by `tokio_postgres::Config` and then ignored.
- **`socket2`.** `socket2 v0.6.7` is already compiled in every build of `kiseri-postgres` through `tokio` (`cargo tree -i socket2`).

## Decisions

- **C1: a statement cache per connection.** `PooledClient` owns a bounded cache from SQL text to `tokio_postgres::Statement`. A hit skips the prepare; a miss prepares and inserts, evicting the least recently used entry when full. Dropping an evicted `Statement` makes `tokio-postgres` close it on the server, so the server-side count stays bounded. The map is written in the crate (a `HashMap` plus a use counter is enough for 100 entries); no LRU crate. All three prepare sites go through it; the streaming site prepares on the `Transaction`, which shares the session, so the cache of the underlying client serves it.
- **C2: a stale cached statement recovers.** A schema change can make the server reject a cached statement with SQLSTATE `0A000` ("cached plan must not change result type"). On that error the entry is evicted. Outside a transaction the statement is prepared again and run once more (the failed run changed nothing); inside one the error is returned, since the transaction is already aborted, and the next run prepares fresh. A statement kiseri compiles from a schema builder, or raw SQL that returns no columns, clears the cache of the connection that ran it, so a migration does not leave its own connection stale.
- **C3: `PostgresDriverBuilder::statement_cache_size(usize)`.** Default 100 entries per connection; `0` turns the cache off and restores today's behavior.
- **C4: `socket2` becomes a direct dependency** (owner-approved, 2026-12-15), at the version already locked, with the features the settings below need, under `runtime-tokio` and `runtime-smol` only. A driver-only build does not pull it in directly.
- **C5: TCP settings reach the runtime.** `Runtime::connect_tcp` gains a third argument, `&TcpOptions`: a public, `#[non_exhaustive]` struct with getters for `keepalive` (on by default, as `tokio-postgres` does), `keepalive_idle`, `keepalive_interval`, `keepalive_retries`, and `user_timeout`, filled from the connection string's `keepalives`, `keepalives_idle`, `keepalives_interval`, `keepalives_retries`, and `tcp_user_timeout`. `TokioRuntime` and `SmolRuntime` apply them through `socket2::SockRef` with one shared private helper; a setting the platform lacks (`tcp_user_timeout` is Linux only, the interval and retry counts vary) is skipped, not an error. `socket2` does not appear in the public API. A custom `Runtime` reads the getters and applies what it can.
- **C6: a health check before handing out an idle connection.** `recycle` sends an empty simple query to a connection idle longer than a threshold, raced against the connect timeout through `Runtime::sleep`. A failure or a timeout drops the connection, and the pool opens a fresh one. This also covers a Unix socket, which keepalive does not.
- **C7: `PostgresDriverBuilder::health_check_after(Option<Duration>)`.** Default `Some(30 s)`; `None` turns the check off. The check's own timeout is the builder's `connect_timeout` (default 5 s), so no second knob.
- **Kysely.** Kysely's `PostgresDriver` uses `pg`, which sends unnamed statements and has no pool health check. Extend K73 with the two builder settings and the cache.

## Owner picks (decided 2026-12-15)

- **Q1:** the Postgres statement cache only. Rejected: also removing the SQLite copies (touches the `Driver` trait or `CompiledQuery`); closing the item as won't fix.
- **Q2:** `socket2` plus a health check (issue-00007 options 2 and 3 together). Rejected: the health check alone (smol keeps no keepalive); documenting the limit only.
- **Q3:** defaults of a 100-entry cache and a check after 30 s idle with a 5 s timeout, both on. Rejected: both off by default.
- **Q4:** plan, pull request, then execute and merge once CI is green, without a separate plan review.

## Execution rules

- One atomic commit per phase, with the message its heading names, pushed to this plan's pull request.
- **Dependencies:** `socket2` only (C4). If anything else seems needed, stop and ask.
- **Public API:** the new items are `TcpOptions` and its getters, the third argument of `Runtime::connect_tcp`, `statement_cache_size`, and `health_check_after`. Every new item ends with `Since v0.1.0.` Any other public change: stop and ask.
- **Validation:** `just verify` and `just test-pg` (three runs) before each code phase commit; `just hack` for phases 1 to 3; `rust-verify-harden` before phase 3 claims done.

## Phases

1. **A bounded statement cache per connection.** C1 to C3. Tests against real Postgres, on tokio and smol where the harness allows: a repeated statement prepares once (read `pg_prepared_statements` from the same session, or count prepares in the driver under `cfg(test)`); the cache never holds more than its size; size `0` prepares every time; after `alter table … add column`, a cached `select *` works again outside a transaction and fails once inside one, then works. Re-run `just bench` and put the new Postgres numbers in issue-00002. _Commit: `feat(postgres): cache prepared statements per connection`._
2. **TCP keepalive and user timeout from the connection string.** C4 and C5. Unit test the shared helper: apply a `TcpOptions` to a connected std socket and read the values back through `socket2`; a test that `TcpOptions` is filled from a connection string. The runtime checks (`runtime/mod.rs` tests) pass the default options. _Commit: `feat(postgres): apply TCP keepalive settings from the connection string`._
3. **A health check for a connection that sat idle.** C6 and C7. Test with the stalling TCP proxy of `driver/tests.rs`, on tokio and smol: a pool of one, a query, the proxy stops forwarding, wait past a short `health_check_after`, and the next query gets a fresh connection within the connect timeout instead of hanging; with `None` the check is skipped (the existing behavior). _Commit: `feat(postgres): check an idle connection before handing it out`._
4. **Docsite sync.** The Postgres driver page (the two builder settings, keepalive from the connection string), "Building your driver" if it shows `Runtime::connect_tcp`, the Limitations page (remove the liveness gap if it is listed), and `## Unreleased` in `docsite/docs/0.x/releases.md`. Run every changed snippet. Validation: `just docsite-build`, `rumdl check .`. _Commit: `docs: the Postgres statement cache and connection health check`._
5. **Agent docs sync and ledger close.** `architecture.md`: a D68 that updates D46 (the cache) and D67 (recycle, the trait's new argument), and the K73 extension. issue-00002's hot-path item split: the Postgres prepare resolved, the SQLite copy stays `considering` with its trigger (the issue stays open); issue-00007 resolved and moved to `archive/` with this plan; `rust.md`, `shape.md`, `crates/AGENTS.md`, and the index where they mention these. _Commit: `docs: record the statement cache and liveness checks and close plan-00011`._
6. **Final validation.** `just verify`, `just hack`, `just test-sqlite`, `just test-pg` three times, and a live CLI run against Postgres (migrate, status, `sql`). _Commit: none if green._

## Explicitly out of scope

- The SQLite copy of large text and blob values (issue-00002's other half; it only matters at 1 MiB and up). It stays `considering` in issue-00002 with its trigger.
- A shared cache across connections, or prepared statements named by the user.
- A health check on every checkout (only after the idle threshold).
