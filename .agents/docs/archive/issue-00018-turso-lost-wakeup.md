---
status: resolved
created: 2026-12-31T18:54:30+07:00
updated: 2027-01-01T01:09:57+07:00
summary: "A block_on that trusts the bare thread park token can sleep after its waker ran; seen in the Turso sync tests, same pattern in the Turso worker."
count: 2
---

# Lost wakeup in the Turso `block_on`

Found by plan-00025 phase 1. Evidence: [audit-00002](../audit/audit-00002-maintainer-baseline.md#c1-turso-sync-timing-2026-12-31).

`std::thread::park` has one token per thread. Code polled by the future may park the same thread for its own reasons and consume the token our waker left. The future then returns `Pending` and the outer `park` waits for a wake that already happened. A `block_on` needs its own flag: set it in `wake`, and park only while it is unset.

## The sync tests can hang

- status: resolved (2026-12-31: the test helper keeps a wake flag; 1,500 four-thread groups passed with no timeout, median 0.99 s)
  area: turso/tests

`crates/kiseri-turso/tests/common/mod.rs:18-35` parks on the bare token. About one four-thread group in 280 stopped in `build()`. With a flag and a bounded park, the stalled case logged that its waker had been called, then passed.

Reproduce: start the server as `just test-turso-sync` does, then repeat `cargo test -p kiseri-turso --all-features --locked --test sync -- --ignored --test-threads=4` with a new server each time and a 12-second limit, for at least 600 groups (about 12 minutes). The bootstrap in `build()` has no timeout of its own, so the wait is unbounded. Close when the helper keeps a flag and 1,500 groups pass.

## The worker thread uses the same pattern

- status: resolved (2026-12-31: `block_on` in `worker.rs` keeps the same flag; `a_wake_is_kept_when_the_future_parks_the_thread_itself` hung before the change and passes after it; `just test-turso` and `just test-turso-sync` pass)
  area: turso

`crates/kiseri-turso/src/worker.rs:26-46` drives every engine call of the driver with the same loop, so a lost wakeup there would leave a statement waiting. **Not observed**: no hang was seen in a statement, and whether the engine parks the thread while it is polled is unknown. The same loop is in test-only code: the test modules of `worker.rs`, `channel.rs` and `oneshot.rs` in the embedded drivers, and `src/test_driver.rs` in the MySQL and SQL Server crates. This is a driver change: it needs the owner's scope and the real Turso suites.

Likely source of the lost token, not proven: `turso_core` initializes a process-wide `OnceLock` (`ext/mod.rs:327`), and on macOS a contended `Once` parks the waiting thread. That fits hangs that appeared only in the first bootstrap of a process.

The loops in test-only code of the other crates were left alone: the futures they poll are this repository's own and do not park the thread.
