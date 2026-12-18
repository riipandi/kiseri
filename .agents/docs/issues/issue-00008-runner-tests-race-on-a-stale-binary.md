---
status: open
created: 2026-12-18T05:00:00+07:00
updated: 2026-12-18T16:42:09+07:00
summary: "The kiseri-cli runner tests failed once on macOS under nextest with 'the runner was stopped by a signal' when the example runner binary was stale; a rerun passed. Cause suspected, not proven; low severity."
count: 1
---

# Leftovers of the v0.1.0 final validation

Found by the Phase 8 validation of plan-00016 (`just verify` on macOS, Apple silicon).

## The runner tests race on a stale `migrate` binary

- status: open
  area: kiseri-cli/tests
  summary: the first `just verify` after the code changed failed one test, `rust_migrations::rust_seeds_with_sql_migrations_reach_the_runner_only_for_the_seed_commands` (`kiseri-cli: the runner ... migrate ... was stopped by a signal`); the second run, and the file alone under `cargo nextest run -p kiseri-cli --test rust_migrations`, passed 16 of 16. `crates/kiseri-cli/tests/rust_migrations.rs:16-44` builds `example-cli-migrate-runner` once per process behind a `OnceLock`, and nextest runs each test in its own process, so 16 `cargo build` calls can relink `target/debug/migrate` while another test already runs it. A build that is up to date returns at once, which is why only the first run after a change is exposed. Not reproduced on demand; the CI runs on Linux and has not shown it.
  note: second occurrence on 2026-12-18 (macOS), in the first `just verify` after plan-00017 Phase 8 changed the features of `kiseri-cli`: `rust_migrations::a_failing_rust_seed_is_rolled_back_and_stops_the_rest` failed with the same "stopped by a signal"; it passed alone three times under `cargo nextest run --workspace --all-features`, and the next full `just verify` passed. Still not seen in CI. The trigger below has fired, so the harness fix is the next thing to do for this item.
  trigger: a second occurrence, or one in CI. The fix would build the runner once before the tests (a build step in `just test`, or a file lock around the build) and is a test-harness change only.
