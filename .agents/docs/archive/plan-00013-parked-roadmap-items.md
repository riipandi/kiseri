---
status: done
created: 2026-12-15T20:00:00+07:00
updated: 2026-12-16T18:30:00+07:00
phases:
    - id: 1
      title: A dropped stream emits a cancelled event
      status: done
    - id: 2
      title: Rust seeds
      status: done
    - id: 3
      title: Docsite sync
      status: done
    - id: 4
      title: Agent docs sync and ledger close
      status: done
    - id: 5
      title: Final validation
      status: done
      note: "Gates green on the final tree (just verify, hack, test-sqlite, test-pg), live runs of seed:run on SQLite and Postgres through the runner, security review of main..HEAD with no finding; CI results are in the pull request (#46)."
---

# The parked roadmap items RI-2 and RI-6

## Objective

This plan closes two of the parked roadmap items:

- RI-2: a stream that is dropped emits no `tracing` event.
- RI-6: seeds can only be written in SQL.

RI-7 (Windows) stays parked: the owner deferred it on 2026-12-15 (Q3). RI-1 and RI-5 are folded into plan-00012, and RI-3 and RI-4 have landed. The two items are small and do not depend on each other, so they share one plan and one pull request, with a phase each. The plan runs in parallel with plan-00012, so the owner can review both at the same time.

## Current state (verified in the tree, 2026-12-15, `main` at `0ced43f`)

- **RI-2.**
  - `drive` emits the `tracing` event when the driver's stream ends or fails (`crates/kiseri/src/executor.rs:469`, `:488`). Its doc comment says a stream dropped before its end emits none (`executor.rs:443-445`).
  - `outcome` is `ok` or the snake_case kind of the error (`crates/kiseri/src/query_log.rs:10`).
  - `emit` takes the query, the parameter flag, the start time, and a `Tally` (`query_log.rs:59`).
- **RI-6.**
  - `seed:run` loads `.sql` files and rejects an `.rs` file by name (`crates/kiseri-cli/src/seed.rs:50`, `:61`; test at `:156`). D64 records the seed rules.
  - Rust migrations are built with `Migration::rust(file_name, source, up: MigrationFn)`, where `MigrationFn = for<'a> fn(&'a QueryCreator) -> BoxFuture<'a, Result<()>>` (`crates/kiseri/src/migration/migration.rs:18`, `:152`). `kiseri::migrations!` (`crates/kiseri-macros/src/migrations.rs`) embeds them.
  - `kiseri_cli::run(migrations: Vec<Migration>) -> ExitCode` is the entry point of the user's binary (`crates/kiseri-cli/src/lib.rs:83`).
  - `seed:` commands never go to the runner (D64).

## Decisions

- **R1 (RI-2): a stream dropped before its end emits one event.**
  - The event has `outcome = "cancelled"` and carries the rows read so far and the time until the drop.
  - It comes from a drop guard in `drive`'s future that fires only if no event was emitted yet. A stream that ends or fails still emits exactly one event.
  - The doc comment at `executor.rs:443` changes to match.
- **R2 (RI-6): a Rust seed mirrors a Rust migration.**
  - `kiseri::seeds!("seeds")` embeds the `.rs` and `.sql` files of the folder at compile time.
  - A Rust seed exports `fn seed(db: &QueryCreator) -> BoxFuture<'_, Result<()>>`, the same shape as a migration's `up`.
  - The seeds of one folder run in file name order. Each runs in its own transaction, as D64 does for SQL seeds.
  - When the folder holds an `.rs` seed, `seed:run` (and the `--seed` flags) goes to the `[migrations] runner`, as D61 does for migrations.
  - When no runner is set, the `kiseri` binary still refuses a Rust seed, and the error names the `runner` key.
- **Parallel work with plan-00012.**
  - Both plans touch `architecture.md` (K and D numbers), `docsite/docs/0.x/releases.md`, and `crates/kiseri/src/executor.rs`, which plan-00012 phase 7 also changes.
  - Whichever branch merges second rebases and takes the next free K and D numbers at that point.
  - RI-2's guard is written so the plugin hook can wrap `drive` without moving the guard.

## Owner picks (decided 2026-12-15)

- **Q1:** a dropped stream emits `outcome = "cancelled"`, with the rows read so far and the time elapsed. Rejected: `dropped`.
- **Q2:** `kiseri_cli::run(migrations, seeds)`. The signature gains `seeds: Vec<Seed>`, and a binary without seeds passes `Vec::new()`. There is no shim. `Seed` and `seeds!` live in `kiseri` next to `Migration` and `migrations!`, so an application can run its seeds without the CLI. Rejected: a second entry point `run_with_seeds`; an `Embedded` builder.
- **Q3:** Windows is deferred. RI-7 stays parked with its unlock (a Windows user or a Windows CI target). Rejected for now: a CI job, a release archive, a manual run.
- **Q4:** does not apply, since there is no Windows job.

## Approval

The owner approved the plan on 2026-12-16 and covered phases 1 to 5, to run in order on `feat/parked-roadmap-items`: the picks Q1 to Q3 stand as written, and `QueryCreator::fn_()` is kept. The work ships in v0.1.0. The pull request is opened as a draft after phase 1 and is merged only on the owner's word.

## Findings against the tree at `0082440` (2026-12-16)

The plan was written against `0ced43f`; plan-00012 and D69, D70 landed since, so the next free numbers are K104 and D71.

- Every cited line number has moved (`executor.rs`, `query_log.rs`, `seed.rs`, `migration.rs`, `lib.rs`); the shapes the plan names are all still there.
- D22 carried a sentence that `QueryId` has no `Display`; RI-5 landed, so the sentence was already stale.
- plan-00012 phase 7 has landed, so "RI-2's guard is written so the plugin hook can wrap `drive`" is moot: `drive` already runs `transform_result` per chunk, and the guard is `StreamLog` (`query_log.rs`).
- R2 says a Rust seed exports `fn seed(db) -> BoxFuture`. A migration file exports `pub async fn up(db: &QueryCreator) -> Result<()>` and the macro boxes it, so a seed file exports `pub async fn seed(db: &QueryCreator) -> Result<()>` and `seeds!` boxes it (the `Seed::rust` function pointer has the boxed shape).
- A dropped stream's level is not in the plan: `DEBUG`, since nothing failed (recorded in D22).
- `Seed::rust(file_name, run)` takes no source text (nothing records a checksum), unlike `Migration::rust`; `Seed::validate` is the one public method the plan did not name, so `run` can check every seed before the first one runs (D71).
- Rust seeds also made `run_in_transaction` of the CLI's `Session` dead; it is removed, and `Seed::run` is the only transaction path.

Phase 1 also needed `tracing` as a dependency of `kiseri-conformance` (publish = false, already an approved crate), so the three event cases run on SQLite and Postgres through the shared suite.

## Execution rules

- One branch (`feat/parked-roadmap-items`) and one pull request (this plan's). Each phase is one atomic commit with the message its heading names, and it includes its K or D entries, its docs, and its tests. The pull request is merged at the end, on the owner's word.
- Every new public item ends with `Since v0.1.0.`
- **Dependencies.** None.
- **Validation.**
  - Before each code commit: `just verify`, `just hack`, `just test-sqlite`, and `just test-pg`.
  - Phase 2 also runs a live CLI run against a scratch SQLite database under `/tmp`, and against Postgres.
  - `rust-verify-harden` runs before each code phase claims to be done.

## Phases

1. **A dropped stream emits a cancelled event.** R1 and Q1.
   - Tests with the `tracing` feature, on SQLite and Postgres:
     - a stream dropped after one chunk emits one event with the right outcome and row count;
     - a stream read to its end emits one `ok` event;
     - a failing stream emits one error event.
   - Roadmap RI-2 is marked landed.

   Commit: `feat(core): a dropped stream emits a cancelled query event`.

2. **Rust seeds.** R2 and Q2.
   - `Seed`, `seeds!`, the `run` change, `seed:run` through the runner, and the `--seed` flags of `migration:run` and `migration:fresh`.
   - Tests:
     - a folder of mixed `.sql` and `.rs` seeds runs in name order through a user binary;
     - a failing Rust seed rolls back and stops the rest;
     - the `kiseri` binary without a runner names the key;
     - `seeds!` rejects a file it cannot read, at compile time.
   - D64 and K67 are updated, and roadmap RI-6 is marked landed.

   Commit: `feat(cli): seeds written in Rust`.

3. **Docsite sync.**
   - Pages to update:
     - the seeds subpage of the `kiseri` command (Rust seeds, the runner);
     - the logging page (the `cancelled` event);
     - the Limitations page;
     - `## Unreleased` in the release notes.
   - Run every changed snippet. Validation: `just docsite-build` and `rumdl check .`.

   Commit: `docs: Rust seeds and the cancelled stream event`.

4. **Agent docs sync and ledger close.**
   - `architecture.md` (D22, D61, D64, K-rows); `rust.md`, `crates/AGENTS.md`, and the index; the roadmap (RI-2 and RI-6 landed).
   - This plan moves to `archive/`.

   Commit: `docs: record the parked roadmap items and close plan-00013`.

5. **Final validation.** Run `just verify`, `just hack`, `just test-sqlite`, and `just test-pg`, plus a live CLI run with SQL and Rust seeds against both databases. No commit if everything is green.

## Explicitly out of scope

- Windows (RI-7, deferred by the owner on 2026-12-15).
- Recording which seeds ran (D29 stands).
- An event for a non-streamed query that is dropped mid-flight; RI-2 names streams only.
