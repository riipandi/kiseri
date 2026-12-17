---
status: partial
created: 2026-12-18T04:20:00+07:00
plan: plan-00016-first-release
---

# Handover: v0.1.0 is prepared; the dry run, the merge, and the tag are the owner's

## What this session did

Executed plan-00016 phases 1 to 7 on `chore/prepare-first-release` (draft PR #58). The v0.1.0 scope is settled (D74: picks R1 to R9, with R7 replaced by MSRV 1.89 and R3 and R9 extended on 2026-12-18), the code and packaging are done, the docsite and READMEs say "released" in both languages, and the agent docs match the tree. `plan-00016` stays in `plans/` with Phases 8 and 9 open: the `agent-docs` skill archives a finished plan, and this one is not finished. `handover-00013` moved to `archive/` because this one is newer.

**Phases 8 and 9 are open, and their steps belong to the owner:**

1. The release dry run: `gh workflow run release.yml --ref chore/prepare-first-release`, then confirm the four archive jobs pass. A run on `e74b965` (`workflow_dispatch`, run 50157873364) already passed (version job, four builds; publish, tap, and crates jobs skipped), but it predates the preflight step added in `434082d`, so a fresh run is the one that exercises it.
2. `gh secret list` shows `HOMEBREW_TAP_TOKEN` and `CARGO_REGISTRY_TOKEN`. A tag run now fails in its first job if either is empty.
3. Mark PR #58 ready and merge it, on the owner's word. The wording says v0.1.0 is released, so the merge must not sit long before the tag.
4. Phase 9 on `release/v0.1.0` through the `ship` skill: version bump, `## Unreleased` renamed to `## v0.1.0`, the `Since v0.1.0.` audit, the release PR, then the tag, which publishes to crates.io and cannot be undone. The tag waits for the owner's explicit word.

Ledger moves: `architecture.md` gains D74, K34 and K112 point at it; the index counts follow (K1 to K112, D1 to D74); the stale path `0.x/releases.md` became `0.x/en/releases.md` in the ship and triage skills, the agent-docs skill, and the index; `rust.md` says 222 conformance tests under `--all-features` (it said 220; measured with `--list`). No roadmap status changed: RI-8 to RI-10 stay parked, and Phases 0 to 5 were already landed.

## Commits (this slice)

- `docs: settle what v0.1.0 ships and record the rest on the roadmap` (`74afb43`): R1, R2, R4, R5; RI-8 to RI-10; K34.
- `docs: record the owner's picks for the v0.1.0 plan` (`ed90d82`).
- `feat(core): run a raw statement` (`5903560`) and `feat(core): return the affected rows of a raw statement` (`c7fd96a`): `Expression::execute`, `execute_as`, `execute_result`; K112.
- `docs: add a Postgres example` (`b4f93af`): `examples/postgres-basic`.
- `chore: package license files and build docs.rs with every feature` (`de6094e`).
- `ci: check each feature and make the release workflow dry-runnable` (`0d8386b`): R7, R8, R9.
- `docs: describe v0.1.0 as released` (`e74b965`): the wording in both languages.
- `ci: check the release secrets before building the release` (`434082d`): the R9 preflight in the `version` job; the per-job checks removed.
- `docs: record the v0.1.0 scope and close plan-00016`: this slice's ledger commit.

## Phase 8, the agent's part (2026-12-18, head `ad8ac0a`)

All green; nothing needed a code fix, so this slice has no fix commits.

| Check | Result |
| --- | --- |
| `just verify` | green on the second run: 1151 tests, doc tests, `cargo deny` ok. The first run failed one `kiseri-cli` runner test (issue-00008) |
| `just test-sqlite` | 172 passed |
| `just test-pg` | 556 passed, 0 ignored; `a_raw_statement_creates_a_view_that_reads_back` ran on tokio and smol |
| `just hack` | exit 0, 49 feature combinations (the 49 include the examples) |
| `cargo +1.89.0 check --workspace --all-features --all-targets --locked` | ok |
| `cargo publish --workspace --dry-run --locked` | 5 crates packaged and verified at 0.0.0 (the bump is Phase 9); `cargo package --list` shows `LICENSE-MIT` and `LICENSE-APACHE` for each |
| `just docsite-build`, `rumdl check .`, `check-locales` | ok (locales match) |
| Wording `rg` | only the `## Unreleased` heading, the `## v0.0.0` history, and `127.0.0.0/8` in `cli/database.md` |
| `cargo run -p example-postgres-basic` | exit 0 on a scratch database (created and dropped, none left); exit 0 and the skip line without `DATABASE_URL` |

`rust-verify-harden` over `origin/main..HEAD`: no `unwrap` or `expect` outside tests in the new code, no `unsafe`, no lock across an await, no crate-boundary change; `Expression::run` compiles through the same context as a builder, so plugins and the executor apply. `security-review`: the raw statement sends the text as written and binds values (hostile values and quoted identifiers have tests, `crates/kiseri/tests/execute.rs`), a second statement is refused on both databases (conformance case), the CLI is unchanged apart from `publish`, and `release.yml` passes secrets through step `env`, never echoes them, and grants write access only to the publish job. Not changed, for the owner: the release and CI actions are pinned by major tag (`@v7`, `@v2`), not commit SHA, and the `homebrew` job holds the tap token in its job-level `env` for every step; both are low risk and changing the release workflow is the owner's call.

## What stayed open / the trap

- **Phases 8 and 9**: the agent's part of Phase 8 is done (table above); the dry run, `gh secret list`, the ready mark, the merge, and Phase 9 are the owner's.
- **Trap: the CI path filters skip a workflow-only or ledger-only push.** `ci-rust.yml` runs on `crates/**`, `Cargo.*`, and its own files, so a push that changes only `release.yml` or `.agents/` reports no checks on the PR (`gh pr checks` says so); the last runs on the PR are from the Phase 6 commit. The preflight step is validated by a YAML parse only, because `actionlint` is not installed; the tag-run failure path has not run.
- **Trap: the preflight tests for an empty secret, not a valid one.** A wrong or expired `HOMEBREW_TAP_TOKEN` still fails the tap job after the GitHub Release exists, and a bad `CARGO_REGISTRY_TOKEN` fails the crates job.
- **Trap: a failed tag run is re-run, never re-tagged** (`gh run rerun`), as `ship/references/release.md` step 9 says.
- **Trap: `just hack` is slow and can stall under kache.** About an hour cold; the first run stalled for ten minutes in a `kiseri-postgres` doc test behind the `kache` rustdoc shim, and `KACHE=false just hack` finished (the cargo shim still answered, so it is not a clean bypass). Kill and rerun before blaming the code.
- **Trap: do not run a second cargo in the same target dir while `just hack` runs**; use `CARGO_TARGET_DIR` under the scratchpad for the publish dry run and the MSRV check.
