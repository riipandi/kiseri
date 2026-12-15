---
status: awaiting-approval
created: 2026-12-15T20:00:00+07:00
updated: 2026-12-15T20:00:00+07:00
phases:
    - id: 1
      title: A dropped stream emits a cancelled event
      status: pending
    - id: 2
      title: The CLI tests on a Windows runner
      status: pending
    - id: 3
      title: Rust seeds
      status: pending
    - id: 4
      title: Docsite sync
      status: pending
    - id: 5
      title: Agent docs sync and ledger close
      status: pending
    - id: 6
      title: Final validation
      status: pending
---

# The parked roadmap items RI-2, RI-6, and RI-7

## Objective

Close the three roadmap items that are still parked:

- RI-2: a dropped stream emits no `tracing` event.
- RI-6: seeds can only be SQL.
- RI-7: the runner has never run on Windows.

RI-1 and RI-5 are folded into plan-00012, and RI-3 and RI-4 have landed. The three items are small and independent of each other, so they share one plan and one pull request. Each gets its own phase. The plan runs in parallel with plan-00012 so the owner can review both at the same time.

## Current state (verified in the tree, 2026-12-15, `main` at `0ced43f`)

- **RI-2.**
  - `drive` emits the `tracing` event when the driver's stream ends or fails (`crates/kiseri/src/executor.rs:469`, `:488`).
  - Its doc comment says a stream dropped before its end emits none (`executor.rs:443-445`).
  - `outcome` is `ok` or the snake_case kind of the error (`crates/kiseri/src/query_log.rs:10`).
  - `emit` takes the query, the parameter flag, the start time, and a `Tally` (`query_log.rs:59`).
- **RI-6.**
  - `seed:run` loads `.sql` files and rejects an `.rs` file by name (`crates/kiseri-cli/src/seed.rs:50`, `:61`; test at `:156`).
  - D64 records the seed rules.
  - Rust migrations are `Migration::rust(file_name, source, up: MigrationFn)`, where `MigrationFn = for<'a> fn(&'a QueryCreator) -> BoxFuture<'a, Result<()>>` (`crates/kiseri/src/migration/migration.rs:18`, `:152`). They are embedded by `kiseri::migrations!` (`crates/kiseri-macros/src/migrations.rs`).
  - `kiseri_cli::run(migrations: Vec<Migration>) -> ExitCode` is the user binary's entry point (`crates/kiseri-cli/src/lib.rs:83`).
  - `seed:` commands never go to the runner (D64).
- **RI-7.**
  - CI runs on `ubuntu-latest` only (`.github/workflows/ci-rust.yml:50`, `:89`).
  - Release archives are built for macOS and Linux only (`release.yml:76-83`).
  - The runner splits its command line without a shell (`crates/kiseri-cli/src/runner.rs:127`) and starts it with `std::process::Command` (`runner.rs:70`).
  - `crates/kiseri-cli/tests/rust_migrations.rs` exercises the runner.

## Decisions

- **R1 (RI-2): a stream dropped before its end emits one event.** The event has `outcome = "cancelled"` and carries the rows read so far and the duration until the drop. It comes from a drop guard in `drive`'s future that only fires if no event was emitted yet, so a stream that ends or fails still emits exactly one event. The doc comment at `executor.rs:443` changes to match.
- **R2 (RI-6): a Rust seed mirrors a Rust migration.**
  - `kiseri::seeds!("seeds")` embeds the `.rs` and `.sql` files of the folder at compile time.
  - A Rust seed exports `fn seed(db: &QueryCreator) -> BoxFuture<'_, Result<()>>`, the same shape as a migration's `up`.
  - The seeds of one folder run in file name order. Each runs in its own transaction, as D64 does for SQL seeds.
  - A folder that holds an `.rs` seed sends `seed:run` (and the `--seed` flags) to the `[migrations] runner`, as D61 does for migrations.
  - The `kiseri` binary still refuses a Rust seed when no runner is set. The error names the `runner` key.
- **R3 (RI-7): Windows is tested in CI, not shipped.** A `windows-latest` job runs the `kiseri-cli` tests that need no Postgres (SQLite, the runner, `rust_migrations.rs`). Fixes follow for whatever fails, starting with `split` and the program lookup. No Windows release archive is added (Q3).
- **Parallel work with plan-00012.**
  - Both plans touch `architecture.md` (K and D numbers), `docsite/docs/0.x/releases.md`, and `crates/kiseri/src/executor.rs`, which plan-00012 phase 7 also changes.
  - Whichever branch merges second rebases and takes the next free K and D numbers at that point.
  - RI-2's guard is written so the plugin hook can wrap `drive` without moving the guard.

## Open picks (the owner decides before execution)

The recommended option in each pick is marked.

- **Q1: the field value for a dropped stream.**
  1. `outcome = "cancelled"`, with the rows read so far and the elapsed time. **Recommended:** the roadmap entry names `cancelled`, and it matches the query cancellation vocabulary.
  2. `outcome = "dropped"`, to keep "cancelled" for an explicit cancel.
- **Q2: how a Rust seed reaches the user's binary.**
  1. `kiseri_cli::run(migrations, seeds)`. The signature gains `seeds: Vec<Seed>`, and a binary without seeds passes `Vec::new()`. There is no shim, since the project is unreleased. `Seed` and `seeds!` live in `kiseri` beside `Migration` and `migrations!`, so an application can run its seeds without the CLI. **Recommended:** it is one entry point, the same as for migrations.
  2. `kiseri_cli::run` stays as is, and a second function `kiseri_cli::run_with_seeds(migrations, seeds)` is added. Nothing breaks, but there are two entry points.
  3. `kiseri_cli::Embedded::new().migrations(..).seeds(..).run()`, a builder that grows with later embedded kinds. It is the most flexible option, and the most new API.
- **Q3: how far Windows goes.**
  1. A CI job only. The `kiseri-cli` tests run without Postgres on `windows-latest` on every pull request, and the docs say Windows is tested but not packaged. **Recommended:** it is what the unlock asks for, and archives can follow once a Windows user asks.
  2. CI plus an `x86_64-pc-windows-msvc` release archive. Shipping it means signing and install questions (no Homebrew tap on Windows).
  3. A manual run on a Windows machine, with no CI job. It costs nothing in CI minutes, but nothing guards it later.
- **Q4: the CI cost of Q3.**
  1. The Windows job runs on every pull request that touches `crates/kiseri-cli/**` or the workflow, with a 30-minute timeout. **Recommended.**
  2. It runs on every pull request.
  3. It runs only on `main` after a merge.

## Execution rules

- Use one branch (`feat/parked-roadmap-items`) and one pull request (this plan's). Each phase is one atomic commit with the message its heading names, and includes its K or D entries, its docs, and its tests. The pull request is merged at the end, on the owner's word.
- Every new public item ends with `Since v0.1.0.`
- **Dependencies.** None. If Windows needs a crate for the program lookup, stop and ask.
- **Validation.**
  - Run `just verify` and `just hack` before each code commit.
  - Phase 1 also runs `just test-sqlite` and `just test-pg`.
  - Phases 2 and 3 run the CLI tests and a live CLI run against a scratch SQLite database under `/tmp`, and phase 3 against Postgres too.
  - Run `rust-verify-harden` before each code phase is claimed done.

## Phases

1. **A dropped stream emits a cancelled event.** R1 and Q1.
   - Tests with the `tracing` feature on SQLite and Postgres check that:
     - a stream dropped after one chunk emits one event with the right outcome and row count;
     - a stream read to its end emits one `ok` event;
     - a failing stream emits one error event.
   - Roadmap RI-2 is marked landed.

   Commit: `feat(core): a dropped stream emits a cancelled query event`.

2. **The CLI tests on a Windows runner.** R3, Q3, and Q4.
   - Add the job, run it, and fix what fails in `runner.rs`: quoting in `split`, the program lookup with `.exe` and `PATHEXT`, and path separators in messages and tests.
   - The tests that assume a Unix shell or `/tmp` get a portable form, not a `cfg(unix)` skip, unless the behavior is Unix-only by nature.
   - Roadmap RI-7 is marked landed.

   Commit: `ci: run the CLI tests on Windows`. If code had to change: `fix(cli): run the migration runner on Windows`.

3. **Rust seeds.** R2 and Q2.
   - Add `Seed`, `seeds!`, the `run` change, `seed:run` through the runner, and the `--seed` flags of `migration:run` and `migration:fresh`.
   - Tests:
     - a folder of mixed `.sql` and `.rs` seeds runs in name order through a user binary;
     - a failing Rust seed rolls back and stops the rest;
     - the `kiseri` binary without a runner names the key;
     - `seeds!` rejects a file it cannot read, at compile time.
   - Update D64 and K67, and mark roadmap RI-6 landed.

   Commit: `feat(cli): seeds written in Rust`.

4. **Docsite sync.** Update:
   - the seeds subpage of the `kiseri` command (Rust seeds, the runner);
   - the logging page (the `cancelled` event);
   - the installation or CLI page (Windows tested, not packaged);
   - the Limitations page;
   - `## Unreleased` in the release notes.

   Run every changed snippet. Validate with `just docsite-build` and `rumdl check .`.

   Commit: `docs: Rust seeds, the cancelled stream event, and Windows`.

5. **Agent docs sync and ledger close.** Update:
   - `architecture.md` (D22, D61, D64, K-rows);
   - `shape.md` (the Windows CI job);
   - `rust.md`, `crates/AGENTS.md`, and the index;
   - the roadmap (RI-2, RI-6, RI-7 landed).

   Move this plan to `archive/`.

   Commit: `docs: record the parked roadmap items and close plan-00013`.

6. **Final validation.** Run `just verify`, `just hack`, `just test-sqlite`, `just test-pg`, and the Windows job green, plus a live CLI run with SQL and Rust seeds against both databases. No commit if everything is green.

## Explicitly out of scope

- A Windows release archive, a Scoop or winget manifest, and Windows support for the Postgres tests (Q3).
- Recording which seeds ran (D29 stands).
- An event for a non-streamed query that is dropped mid-flight; RI-2 names streams only.
