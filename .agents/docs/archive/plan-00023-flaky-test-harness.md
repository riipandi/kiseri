---
status: done
created: 2026-12-25T00:34:10+07:00
updated: 2026-12-25T00:42:19+07:00
phases:
    - id: 1
      title: Build the example runner once per test run
      status: committed (b7db365)
      note: five runs after a change passed 16 of 16, and the binary was replaced exactly once in each; `cargo test` passes too
    - id: 2
      title: Give the IgnoreQuery case a 60 second deadline
      status: committed (5a6437d)
      note: the case passed on SQL Server 2022 and SQLite
    - id: 3
      title: Agent docs sync, ledger close, handover
      status: committed
      note: the docs commit of this branch; docsite and README n/a
    - id: 4
      title: Final validation
      status: done
      note: `just verify` on macOS and the CI of pull request 103
---

# Stop two false failures of the test suite

## Objective

Two tests fail although the code they test is right: the `kiseri-cli` runner tests on macOS (issue-00008) and the conformance case `ignore_query_lets_the_statement_finish` on a slow host (issue-00013). After this plan the runner is built once per test run and never replaced while a test executes it, and the conformance case waits long enough for a slow server. The boundary: test code and agent docs only. No published crate changes behavior, and no dependency, CI step, or `just` recipe is added.

## Current state (verified in the tree at `552c759` and by probe, 2026-12-25)

- **Every test process builds the runner.** `migrate_example` (`crates/kiseri-cli/tests/rust_migrations.rs:20`) runs `cargo build -p example-cli-migrate-runner` behind a `OnceLock`. nextest gives each test its own process, so the build runs once per test, not once per run. `just test` and the gate job of `ci-rust.yml` both use nextest.
- **On macOS an up-to-date build still replaces the binary.** cargo unlinks `target/debug/migrate` and copies it again, where other systems keep a hard link (`_link_or_copy` in `crates/cargo-util/src/paths.rs`, read at the tag of the installed toolchain). Probe: three builds with nothing to do gave the file three new inodes. This is why CI on Linux has not shown the failure.
- **Replacing a freshly signed binary while it starts gets the process killed.** Probe with a copy of the runner, signed anew each round as a relink does, and 16 workers that each replaced it once under a lock and started it 6 times: 23 rounds gave 627 starts killed by signal 9, 473 good ones, and 1,104 that found no file. Four more hung in `_dyld_start` until they were killed by hand. The same load without the replacement gave 1,344 good starts in 14 rounds.
- **An old binary survives the same treatment.** 224 rounds of build and start on the unchanged `target/debug/migrate`, 8 at a time, all passed. That matches the issue: only the first run after a change failed. The failure itself was not reproduced through nextest.
- **The deadline is one constant for every driver.** The case polls for 10 s (`crates/kiseri-conformance/src/cases/stream.rs:436`).
- **SQL Server's slow statement costs what the host costs.** `slow_number` (`crates/kiseri-mssql/tests/conformance.rs:34`) counts a cross join. It took 1.3 to 1.6 s in three runs on the local 2022 container (amd64 under emulation, idle), so a host about seven times slower passes the deadline. Issue-00013's trigger, a second failure, has not been recorded; the owner asked for the fix anyway (2026-12-25).

## Decisions

- **F1 (2026-12-25): the test harness builds the runner once per nextest run, under a file lock.** `migrate_example` takes `std::fs::File::lock` (stable since Rust 1.89, the MSRV is 1.90) on a file in `CARGO_TARGET_TMPDIR`. The file holds the `NEXTEST_RUN_ID` of the last build and the path of the binary. A process that finds its own run ID there uses the path. Any other builds, then writes both. Without `NEXTEST_RUN_ID` (`cargo test`, one process for the file) the `OnceLock` is enough and the build runs as today. The cost: a second cargo command that builds the runner during a test run can still replace it.
  Rejected: a lock around the build alone. cargo holds such a lock already, and each build would still replace the file under tests that run.
  Rejected: a build step in `just test` and CI. A plain `cargo nextest run` would still race, and the build would have to be written in two places.
  Rejected: a private copy or hard link of the binary per test. A copy can fail with "text file busy" on Linux when another thread forks, and cargo itself avoids starting hard links on macOS.
  Rejected: nextest setup scripts. They need a config file and a second path for `cargo test`.
- **F2 (2026-12-25): the deadline becomes 60 s for every driver.** The case returns as soon as the rows change, so a passing run takes as long as before. The cost: a driver that really loses the statement is reported after 60 s instead of 10.
  Rejected: a deadline in `Profile`. Ten profiles would carry a number that only one needs.
  Rejected: `waitfor delay` in SQL Server's `slow_number`. It is a statement, T-SQL does not take it inside an expression or a function, and the case needs an expression.

## Approval

The owner approved phases 1 to 4 and the merge on 2026-12-25. The main thread ran them, because each was a few tool calls.

## Execution rules

- One commit per phase with the message below, pushed to this plan's pull request. The owner's go-ahead names the phases. Merging waits for the owner.
- Branch: `fix/flaky-test-harness`. No release: nothing a user can see changes, so there is no `Since` line and no release note.
- Stop and report if phase 1 still sees a run where the binary is replaced after the first test started, or if a test is killed by a signal.

## Phases

1. **Build the example runner once per test run** (executor). Change `migrate_example` as F1 says, and rewrite its doc comment: it must state that macOS cargo replaces the file on every build and that a start during the replacement is killed. Validation: touch `crates/kiseri-cli/src/lib.rs`, run `cargo nextest run -p kiseri-cli --all-features --test rust_migrations` while a loop records the inode of `target/debug/migrate`, five times over. All tests pass and the inode changes at most once after the first test starts. Then `cargo test -p kiseri-cli --all-features --test rust_migrations` passes, which covers the path without a run ID. _Commit: `test(cli): build the example runner once per test run`._
2. **Give the `IgnoreQuery` case a 60 second deadline** (executor). Raise the limit at `stream.rs:436`, as a named constant beside `STARTED` whose comment says why it is generous. Validation: the case passes on SQL Server (`just test-mssql ignore_query`) and SQLite (`just test-sqlite ignore_query`), and the output shows that it ran in both. _Commit: `test(conformance): wait longer for a statement that ignores its cancel`._
3. **Agent docs sync, ledger close, handover** (executor). `rust.md` (tests) records the macOS trap and F1. issue-00008 and issue-00013 flip to resolved and archive with this plan, their `index.md` rows move, and a short handover lands. `docsite/docs/`, `README.md`, and the "Differences with Kysely" table: n/a, nothing a user sees changes. Validation: no reference in `.agents/docs/` points at a moved file's old path, and `just format-check` passes. _Commit: `docs: close the flaky test harness plan`._
4. **Final validation** (tester). `just verify` once on macOS, and the pull request's CI. _Commit: none if green._

## Test matrix

| What | How | Green |
| --- | --- | --- |
| Runner tests, nextest | phase 1, five runs after a change | all pass, the binary is replaced at most once |
| Runner tests, `cargo test` | phase 1 | all pass |
| The conformance case | `just test-mssql ignore_query`, `just test-sqlite ignore_query` | runs and passes on both |
| Every other driver | the pull request's CI | green |
| Full gate | `just verify` | green |
| E2E | n/a: no published code changes | |

## Out of scope

- The other `considering` issues. issue-00009 and issue-00011 wait for upstream releases.
- Reporting the replacement to cargo. It is a known workaround there, with its reasons in the source.
