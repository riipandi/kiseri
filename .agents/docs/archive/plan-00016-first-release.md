---
status: done
created: 2026-12-17T03:09:00+07:00
updated: 2026-12-18T05:20:00+07:00
phases:
    - id: 1
      title: Scope records for v0.1.0
      status: done
      note: R1, R2, R4, R5 recorded; the roadmap has RI-8 to RI-10, K34 rewritten, 15 examples
    - id: 2
      title: Run a raw statement
      status: done
      note: Expression::execute, execute_as, and execute_result take &QueryCreator; K112; a conformance case on SQLite and Postgres
    - id: 3
      title: A Postgres example
      status: done
      note: examples/postgres-basic; 16 examples; skips without DATABASE_URL
    - id: 4
      title: Crate packaging and docs.rs
      status: done
      note: license copies in the 5 published crates; homepage; docs.rs all-features and doc_cfg on 3 crates; CI and just doc run --all-features
    - id: 5
      title: CI and release workflow hardening
      status: done
      note: R7 (rust-version 1.89, MSRV job), R8 (feature check job), R9 (tag run fails without a secret, in a preflight step of the first job); workflow_dispatch path was already in release.yml; ship skill paths and wording step
    - id: 6
      title: The released wording, docsite and READMEs
      status: done
      note: 78 callouts removed; installation on crates.io; home copy keys renamed; faq licensing entry; remaining rg hits are the Unreleased heading, the v0.0.0 history, and 0.0.0.0 in cli/database.md. Must not merge before Phase 9 is ready to tag
    - id: 7
      title: Agent docs sync and ledger close
      status: done
      note: D74 records R1 to R9; K34 and K112 point at it; handover-00014 written; the plan stays in plans/ because phases 8 and 9 are open
    - id: 8
      title: Final validation and the release dry run
      status: done
      note: "done 2026-12-18. Agent side at ad8ac0a: verify (1151 tests), test-sqlite, test-pg (556), hack (49 combinations), MSRV 1.89 check, publish dry run (5 crates, both license files each), docsite build, rumdl, check-locales, the wording rg, the Postgres example on a scratch database; harden and security review found nothing to fix (issue-00008 records one macOS test flake). The workflow_dispatch dry run on ad8ac0a passed, gh secret list shows both publish secrets, a docs-versus-code audit landed as 514aaae (a stream connection fix) and 338d874, and PR #58 merged as 257daa3"
    - id: 9
      title: Cut v0.1.0
      status: done
      note: "done 2026-12-18: release PR #59 merged as dd2a84d, tag v0.1.0 pushed; release run 50166825641 green (four archives, GitHub Release marked Latest, tap commit `kiseri 0.1.0`, crates.io serves 0.1.0 for kiseri, kiseri-macros, kiseri-sqlite, kiseri-postgres, kiseri-cli; `cargo binstall --dry-run kiseri-cli` resolves on aarch64-apple-darwin)"
---

# Ship v0.1.0: close the scope, package the crates, and cut the first release

## Objective

v0.1.0 is Kiseri's first real release; crates.io holds 0.0.0 placeholders. Roadmap Phases 0 to 5 have landed (`roadmap-00001-port-phases.md:14-21`), and the owner set the driver targets on 2026-12-17: v0.1.0 ships SQLite and Postgres, Turso and libSQL follow in v0.2.0 (`roadmap-00002-database-drivers.md`, "Release targets"). After this plan:

- Every v0.1.0 scope gap is either built or recorded as later work, so no page promises what the tree lacks.
- Every published crate packages its license files, its docs.rs build shows every feature, and `cargo publish --workspace --dry-run` passes.
- The release workflow has run once end to end without publishing, and both publish secrets are confirmed.
- No page, README, or homepage text says "unreleased" or "0.0.0" for what v0.1.0 ships, in English and Indonesian.
- `v0.1.0` is tagged, and the GitHub Release, the Homebrew tap, and crates.io all serve it.

## Current state (verified in the tree, 2026-12-17, `main` at `48c0f35`)

Two read-only audits ran on 2026-12-17 (features and quality, about 90%; release engineering, about 66%). Their evidence, rechecked where cited:

- **Gates.** `just verify` (1133 tests), `just test-sqlite` (110 conformance cases), `just test-pg`, and `cargo hack test --workspace --each-feature` all pass. No `todo!`, `unimplemented!`, `TODO`, or `FIXME` in `crates/` or `examples/`; `unsafe_code = "forbid"`.
- **Packaging.** `cargo publish --workspace --dry-run --locked` passes for the 7 publishable crates; `publish = false` is set on `kiseri-conformance` and the 15 examples. No crate packages `LICENSE-MIT` or `LICENSE-APACHE` (`cargo package --list`). `[workspace.package]` has no `homepage` (`Cargo.toml:3-11`). No crate has `[package.metadata.docs.rs]`, and `kiseri` has no default features, so docs.rs would hide `macros`, `json`, `uuid`, `jiff`, and `tracing`.
- **Stub crates.** `kiseri-turso` and `kiseri-libsql` have no API (`crates/kiseri-turso/src/lib.rs:1-4`) and would publish at 0.1.0.
- **Raw SQL.** `crates/kiseri/src/raw_builder/sql.rs:72-127` has `raw`, `id`, `ref_`, `table`, `val`, `lit`, and `join`, each returning an `Expression`; nothing executes one as a whole statement (Kysely: `sql\`…\`.execute(db)`). A Rust migration therefore cannot run raw DDL. `limitations.md` documents the gap; no K-row records it.
- **Schema scope.** `docsite/docs/0.x/en/guide/schema/index.md:31` says views, schemas, and types are "on the roadmap"; the roadmap page does not list them, and K34 (`architecture.md:82`) says they "wait for roadmap Phase 4", which landed without them.
- **Postgres gaps.** No decimal or array `Value` (`crates/kiseri/src/value.rs:12-47`); `numeric` reads as text, arrays, `interval`, and `inet` fail decode (`postgres.md`, documented). The CLI has no TLS, so `sslmode=require` fails (`cli/index.md:178`).
- **Examples.** All 15 examples use SQLite (`examples/`); `examples.md:22` says there is no Postgres one. `README.md:32` and `releases.md:160` say thirteen.
- **Release workflow.** `.github/workflows/release.yml` builds four archives (two macOS, two Linux via zigbuild), creates the GitHub Release from the `## vX.Y.Z` section, pushes the tap formula, and runs `cargo publish --workspace`. Its only run was `v0.0.0`, before the current matrix. The tap and crates.io jobs succeed when their secret is unset (`:202-203`, `:234-235`). The ship skill cites `docsite/docs/0.x/releases.md`; the page is `0.x/en/releases.md` (`ship/SKILL.md:90`, `ship/references/release.md:7,31`).
- **CI.** Ubuntu only; Postgres 17, 18, 19; no `cargo hack` job; `rust-version = "1.100"` equals the pinned toolchain.
- **Wording.** 108 files say "unreleased", "0.0.0", or "until v0.1.0", including 39 `:::warning Unreleased` pages per language, the three READMEs, `installation.md` (path dependencies), `cli/index.md:39` (`kiseri 0.0.0`), `limitations.md`, `roadmap.md`, the comparison "Maturity" rows, and `theme/home-copy/{en,id}.ts`.
- **Release notes.** `## Unreleased` has a summary, six highlights, and "All changes (140)" with 140 entries.

## Owner picks (all accepted 2026-12-18)

Each pick has a recommendation; the owner's reply records them here with the date.

| ID | Question | Recommended |
| --- | --- | --- |
| R1 | Do `kiseri-turso` and `kiseri-libsql` publish at 0.1.0 as empty crates? | No: `publish = false` until v0.2.0, and the install table drops them. An empty 0.1.0 on crates.io looks like a broken release. Accepted 2026-12-18. |
| R2 | Views, schemas, and custom types in the schema builder | After v0.1.0: a roadmap entry, a K34 fix, a Limitations line, and "run it as raw SQL" pointing at R3. Accepted 2026-12-18 (RI-8; until R3 lands the docs point at a SQL migration file, `kiseri sql`, or the user's driver). |
| R3 | A raw statement that runs | In v0.1.0, as `Expression::execute(&db)` and `Expression::execute_as::<T>(&db)` beside the existing builders' methods, the Kysely shape (`sql\`…\`.execute(db)`). It lets a Rust migration run raw DDL. Accepted 2026-12-18. |
| R4 | TLS in the `kiseri` CLI | After v0.1.0: it needs a TLS crate (a new dependency). Recorded on the roadmap; the library's `tls` feature already works. Accepted 2026-12-18 (RI-9). |
| R5 | Postgres `numeric`, arrays, `interval`, `inet` values | After v0.1.0, recorded on the roadmap; documented today. Accepted 2026-12-18 (RI-10). |
| R6 | A Postgres example crate | In v0.1.0: `examples/postgres-basic/`, small, and skipped in CI without `DATABASE_URL`. Accepted 2026-12-18. |
| R7 | MSRV | Keep `rust-version = "1.100"` and state the policy ("the toolchain the release was built with") in `CONTRIBUTING.md`. Replaced 2026-12-18 after a dependency MSRV analysis: `rust-version = "1.89"`, the lowest toolchain that compiles every published crate with every feature (`uuid` 1.29.3 and `rusqlite` 0.44.0 declare 1.89.0; Kiseri's own let-chains need 1.88). `rust-toolchain.toml` stays at 1.100.0 as the build toolchain. A CI job runs `cargo +1.89.0 check --workspace --all-features --all-targets --locked`, check only: a test run on 1.89 fails `crates/kiseri/tests/from_row.rs:222`, which asserts std's error wording. |
| R8 | `cargo hack --each-feature` in CI | Yes, a check job (`cargo hack check`), not the full test run. Accepted 2026-12-18. |
| R9 | A tag run with an unset publish secret | Fail the job on a tag push instead of succeeding. Accepted 2026-12-18; extended 2026-12-18: preflight before the release. The first job (`version`) fails a tag run when either secret is empty, before anything is built or released; the per-job checks in the tap and crates.io jobs were removed as redundant (a run's secrets do not change). A `workflow_dispatch` run skips the check. |

## Decisions

- **One release for every crate.** All crates share the workspace version (`release.md`, "Version"); v0.1.0 bumps them together. Not revisited.
- **Raw execution follows Kysely (R3).** Kysely's `RawBuilder` is both an expression and an executable query. Kiseri's `raw` already returns an `Expression`; adding `execute` and `execute_as` to it is the smallest change and matches the Kysely call. Rejected: a separate `RawQuery` type (a second type for one call), and `db.execute_raw(expr)` (a method name Kysely does not have). Executing a fragment (`val(1)`) is the user's mistake, as in Kysely.
- **No new dependency.** Every phase uses what the lockfile has. R4 and R5 stay out because they would need one or a large `Value` change.
- **The release dry run uses `workflow_dispatch`.** It builds and uploads the archives as a workflow artifact and never publishes; a tag is the only path to crates.io (`release.md`, step 8).
- **Wording flips in the release PR's sibling, not the release PR.** Phase 6 lands the "released" text on `main` before the tag, worded for v0.1.0, so the site never says "unreleased" after the tag; the release PR (Phase 9) only bumps the version and renames the notes section.

## Execution rules

- Branch `chore/prepare-first-release`, one draft PR. Each phase is one commit with the message below, pushed to that PR. Phase 9 runs on its own branch `release/v0.1.0` through the `ship` skill.
- New public items end their doc comment with `Since v0.1.0.`; a Kysely difference gets a K-row in the same commit.
- Docs land in the commit that changes behavior, in both languages; `node docsite/scripts/check-locales.mjs` passes after every phase.
- Gates per phase: `just verify`; plus `just test-sqlite` and `just test-pg` for Phases 2 and 3; plus `just docsite-build` and `rumdl check .` for any docs change.
- Ask before: a public API beyond R3, a new dependency, a change to emitted SQL, and the tag push (Phase 9). Never print `DATABASE_URL`; drop only databases a phase creates.

## Phases

1. **Scope records for v0.1.0.**
   - **Lands.** R1: `publish = false` on `kiseri-turso` and `kiseri-libsql`, and their rows leave the install table. R2, R4, R5: roadmap entries in `roadmap-00002` (or a new section of `roadmap-00001`) with unlocks; K34 rewritten; `limitations.md` and `schema/index.md` point at the roadmap entry instead of an unlisted promise. Example count fixed to 15 in `README.md` and `releases.md`.
   - **Validation.** `cargo publish --workspace --dry-run` lists 5 crates; `rg -n "on the roadmap" docsite/docs` hits only entries that exist on the roadmap page.
   - _Commit: `docs: settle what v0.1.0 ships and record the rest on the roadmap`._
2. **Run a raw statement (R3).**
   - **Lands.** `execute` and `execute_as` on `Expression` (or the raw builder's type if the tree routes it differently), the docs in `query-builder` and the raw SQL page, a Rust migration example that runs raw DDL, the K-row, and a release-notes entry.
   - **Validation.** SQL snapshot tests per dialect; a conformance case that runs `create view` through a raw statement on SQLite and Postgres; `security-review` on the raw path.
   - _Commit: `feat(core): run a raw statement`._
3. **A Postgres example (R6).**
   - **Lands.** `examples/postgres-basic/`: connect, create a table, insert, select into a struct, in a transaction; README; `examples.md` row; the homepage count.
   - **Validation.** `cargo run -p example-postgres-basic` against a scratch database created and dropped in the run; it exits 0 and prints a skip line without `DATABASE_URL`.
   - _Commit: `docs: add a Postgres example`._
4. **Crate packaging and docs.rs.**
   - **Lands.** `LICENSE-MIT` and `LICENSE-APACHE` in every published crate (copies, since `cargo package` does not follow a symlink outside the crate); `homepage = "https://riipandi.github.io/kiseri"` in `[workspace.package]`; `[package.metadata.docs.rs] all-features = true` (with `rustdoc-args = ["--cfg", "docsrs"]`) on crates with optional features; the CI doc step runs `--all-features`.
   - **Validation.** `cargo package --list -p <crate>` shows both license files for each published crate; `RUSTDOCFLAGS="-D warnings --cfg docsrs" cargo doc --workspace --no-deps --all-features` passes.
   - _Commit: `chore: package license files and build docs.rs with every feature`._
5. **CI and release workflow hardening.**
   - **Lands.** R8: a `cargo hack check --workspace --each-feature` job. R9: the tap and crates.io jobs fail on a tag push with an unset secret. A `workflow_dispatch` path in `release.yml` that builds all four archives and uploads them as an artifact without a release. The ship skill's release-notes path fixed to `0.x/en/releases.md`, and its steps gain the wording check from Phase 6. R7: `rust-version = "1.89"` in `[workspace.package]`; an MSRV CI job that installs 1.89.0 itself (the `setup-sdk-rust` action installs the pinned 1.100) and runs the check above; the policy line in `CONTRIBUTING.md` (1.89, checked on every pull request, a bump is a reviewed change, the pinned build toolchain is newer); the README badge and `shape.md` say the MSRV and the build toolchain differ.
   - **Validation.** `actionlint` if installed, otherwise a YAML parse; the new CI job green on the PR.
   - _Commit: `ci: check each feature and make the release workflow dry-runnable`._
6. **The released wording, docsite and READMEs.**
   - **Lands.** Every "unreleased", "0.0.0", and "until v0.1.0" statement about what v0.1.0 ships becomes released wording, in both languages: the `:::warning Unreleased` callouts removed from shipped pages (kept, as "Planned", on planned pages), `installation.md` switched to `cargo add kiseri kiseri-sqlite` and the crates.io versions, `cli/index.md` version output, `limitations.md`, `roadmap.md` ("Done" with the release), comparison "Maturity" rows, homepage copy, and the three READMEs. `guide/faq.md` gains a licensing entry in both languages: `MIT OR Apache-2.0` at the user's option, fine in commercial and closed-source projects under the chosen license's terms, and contributions licensed the same way (check `CONTRIBUTING.md` and the README for the contribution clause before stating it). The text names v0.1.0 as released, so it must not merge before Phase 9 is ready to tag.
   - **Validation.** `rg -n -i "unreleased|0\.0\.0|until v0\.1\.0" docsite/docs README.md crates/*/README.md docsite/theme` returns only the release notes `## Unreleased` heading and planned-driver pages; `just docsite-build`; `check-locales`.
   - _Commit: `docs: describe v0.1.0 as released`._
7. **Agent docs sync and ledger close.**
   - **Lands.** `architecture.md` (K-rows, K34, a D74 for the v0.1.0 scope picks R1 to R9), `shape.md` counts, `index.md` rows, roadmap statuses, the plan archived, a handover.
   - _Commit: `docs: record the v0.1.0 scope and close plan-00016`._
8. **Final validation and the release dry run.**
   - **Runs.** The test matrix; `rust-verify-harden`; `security-review` over `origin/main..HEAD`; `cargo publish --workspace --dry-run --locked`; the owner runs `gh workflow run release.yml --ref chore/prepare-first-release` and confirms the four archive jobs pass; the owner confirms `HOMEBREW_TAP_TOKEN` and `CARGO_REGISTRY_TOKEN` exist (`gh secret list`). Then the PR is marked ready, and it merges on the owner's word.
   - _Commit: none if green._
9. **Cut v0.1.0.**
   - **Runs.** The `ship` skill's release steps (`ship/references/release.md` 1 to 10) on `release/v0.1.0`: version bump in `Cargo.toml` and the `kiseri*` workspace dependencies, `## Unreleased` renamed to `## v0.1.0` with the date, `Since v0.1.0.` audit, gate, release PR, merge, then the tag on the owner's word, the workflow watched, and every channel checked (GitHub assets, tap formula, `cargo search`, `cargo binstall --dry-run`).
   - _Commit: `chore(release): 0.1.0`._

## Test matrix

| What | How | Green |
| --- | --- | --- |
| Unit and snapshots | `just verify` | Raw execution SQL per dialect |
| Integration | `just test-sqlite`, `just test-pg` | The raw-statement conformance case on both databases |
| Features | `just hack`, the new CI job | Every feature builds |
| Packaging | `cargo publish --workspace --dry-run --locked` | 5 crates, each with both license files |
| Docs | `just docsite-build`, `rumdl check .`, `check-locales`, the wording `rg` | No dead links; no stale "unreleased" text |
| Release | `workflow_dispatch` dry run, then the tag run | Four archives; then GitHub, tap, and crates.io serve 0.1.0 |
| Example | `cargo run -p example-postgres-basic` | Exits 0 on a scratch database |
| E2E | n/a | No browser app beyond the docsite build |

## Explicitly out of scope

- Turso and libSQL drivers (v0.2.0) and the drivers of `roadmap-00002`.
- Views, schemas, and custom types in the schema builder (R2), CLI TLS (R4), and the Postgres value types (R5), unless the owner picks otherwise.
- Windows archives and a Windows test runner (RI-7).
- `cargo-semver-checks`, which matters from the second release.

## Undo

Phases 1 to 8 are ordinary commits on a PR and revert cleanly. Phase 9's tag publishes to crates.io, which cannot be deleted, only yanked: the owner's go-ahead for the tag is asked in the turn, and a failed run is never re-tagged.
