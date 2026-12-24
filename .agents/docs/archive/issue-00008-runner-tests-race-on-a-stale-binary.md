---
status: resolved
created: 2026-12-18T05:00:00+07:00
updated: 2026-12-25T00:42:19+07:00
summary: "The kiseri-cli runner tests failed once on macOS under nextest with 'the runner was stopped by a signal' when the example runner binary was stale; a rerun passed, four times so far. Cause found 2026-12-25: on macOS every cargo build replaces the binary, and a start during the replacement is killed. Fixed in b7db365: the runner is built once per nextest run."
count: 1
---

# Leftovers of the v0.1.0 final validation

Found by the Phase 8 validation of plan-00016 (`just verify` on macOS, Apple silicon).

## The runner tests race on a stale `migrate` binary

- status: resolved (2026-12-25; plan-00023 phase 1, `b7db365`)
  area: kiseri-cli/tests
  summary: the first `just verify` after the code changed failed one test, `rust_migrations::rust_seeds_with_sql_migrations_reach_the_runner_only_for_the_seed_commands` (`kiseri-cli: the runner ... migrate ... was stopped by a signal`); the second run, and the file alone under `cargo nextest run -p kiseri-cli --test rust_migrations`, passed 16 of 16. `crates/kiseri-cli/tests/rust_migrations.rs:16-44` builds `example-cli-migrate-runner` once per process behind a `OnceLock`, and nextest runs each test in its own process, so 16 `cargo build` calls can relink `target/debug/migrate` while another test already runs it. A build that is up to date returns at once, which is why only the first run after a change is exposed. Not reproduced on demand; the CI runs on Linux and has not shown it.
  note: second occurrence on 2026-12-18 (macOS), in the first `just verify` after plan-00017 Phase 8 changed the features of `kiseri-cli`: `rust_migrations::a_failing_rust_seed_is_rolled_back_and_stops_the_rest` failed with the same "stopped by a signal"; it passed alone three times under `cargo nextest run --workspace --all-features`, and the next full `just verify` passed. Still not seen in CI. The trigger below has fired, so the harness fix is the next thing to do for this item.
  note: third and fourth occurrences on 2026-12-20 (macOS), on branch `feat/mysql-and-mariadb-driver`, in `just verify` after plan-00018 Phase 1 and again after Phase 3: `rust_migrations::the_runner_gets_the_checksum_flag_of_rollback_and_reset` failed both times; each passed on rerun. Still not seen in CI. The trigger below has fired twice over (a second occurrence on 2026-12-18, two more now), and the failing test differs each time, which fits the build race and not one bad test. The fix is a candidate for v0.3.1, beside the stream decode fix (RI-11).
  cause (2026-12-25): on macOS cargo unlinks and copies the binary on every build, an up-to-date one too, so each test process replaces the file that the others start. With a freshly signed binary such starts are killed: 627 of 2,208 in a simulation, none of 1,344 without the replacement. Linux keeps a hard link, which is why CI has not shown it. The suspicion above, that the calls relink the binary, was close but not exact. A file lock around the build alone would not help. The probes are in plan-00023, "Current state".
  plan: plan-00023 phase 1
  trigger: a second occurrence, or one in CI (fired). Closed; a new "stopped by a signal" reopens it. The fix would build the runner once before the tests (a build step in `just test`, or a file lock around the build) and is a test-harness change only.
