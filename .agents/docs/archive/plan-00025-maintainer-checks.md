---
status: done
created: 2026-12-31T06:25:54+07:00
updated: 2027-01-01T16:42:22+07:00
phases:
    - id: 1
      title: Isolate Turso sync timing
      status: committed (0e777a9)
      note: C1 reproduced as a lost wakeup, not instrumentation; cause in issue-00018, fix needs its own scope
    - id: 2
      title: Establish reproducible coverage
      status: committed (a03b2cf)
      note: C2 resolved; 91.96% lines without conformance in two matching runs, report-only
    - id: 3
      title: Select example changes and run a smoke test
      status: committed (b57b5b8)
      note: M1 resolved; selectors simulated for six paths, first hosted run still to come
    - id: 4
      title: Review dependency ownership and nested updates
      status: committed (b056b8f, 8f2f6df)
      note: M3 resolved; 34 direct packages decided, libsql 0.10.1 and turso pre.13 to investigate
    - id: 5
      title: Exercise traversal and transformation contracts
      status: committed (ab996a2)
      note: 27 statements, six contracts, four mutations caught; core tests alone 88.40% to 93.44%
    - id: 6
      title: Diagnose discarded SELECT queries
      status: committed (fb0315e)
      note: M5 resolved for v0.11.0; release note entry needs its pull request link
    - id: 7
      title: Triage Rust diagnostics and defensive contracts
      status: committed (8f648f2)
      note: 1,716 diagnostics in nine groups, none promoted; control map with two undecided gaps
    - id: 8
      title: Measure performance and resource use
      status: committed (255e780)
      note: Five measured runs, memory, size and a 15-minute run recorded; single host, no budget set
    - id: 9
      title: Test packaged CLI artifacts before promotion
      status: done
      note: M2 resolved; native images verified before manifest promotion in run 53116656608
    - id: 10
      title: Synchronize maintainer and user documentation
      status: committed (98f2014)
      note: M4 resolved; locales match; repeat the sweep if phase 5 changes guidance
    - id: 11
      title: Validate and hand over the results
      status: done
      note: just verify green on ab996a2; handover-00026 written; phase 9 verified on v0.11.0
---

# Maintainer improvements after the v0.10.0 baseline

## Objective and handoff

Give the next agent a reproducible way to improve verification, API diagnostics and distribution without changing SQL or redesigning the drivers. Work on `feat/maintainer-audit`. Read [audit-00002](../audit/audit-00002-maintainer-baseline.md), [issue-00016](../archive/issue-00016-maintainer-baseline.md) and [issue-00017](../archive/issue-00017-coverage-reproducibility.md) first. C1 and C2 below refer to the first and second items of issue-00017. This revision replaces the earlier six-phase numbering; no phase had started.

**Decision record, 2026-12-31:** the owner accepted the recommendations and reserved execution for another agent in a later session. Design choices are settled. No phase is authorized in the planning session. The next agent must receive the phase range before editing. Do not ask again about settled choices unless new evidence changes the cost or scope.

**Execution grant, 2026-12-31:** the owner authorized phases 1 through 11 with their commits and pushes. Merge, publication, tags and releases stay excluded.

**Closeout, 2027-01-01:** Hosted image smoke checks passed on both platforms before manifest promotion in [run 53116656608](https://github.com/riipandi/kiseri/actions/runs/53116656608). The earlier manual workflow passed both Homebrew install checks. See [audit-00002](../audit/audit-00002-maintainer-baseline.md).

## Current state

| Evidence at `3cc5412` | Consequence |
| --- | --- |
| `Cargo.toml:3,6-8,15-19`, `.github/workflows/ci-rust.yml:165-191` | 12 crates and 16 examples; 8/8 locked checks on Rust 1.90 ARM64 macOS and 94 feature checks passed. Keep the declared floor. This is not evidence for every target. |
| `crates/kiseri-turso/tests/sync.rs:163-188`, `scripts/task-quality.just:46-75` | Normal sync passed. A four-thread instrumented group exceeded 115 seconds; the isolated case passed in 0.77 seconds. Cause unknown. |
| [Coverage evidence](../audit/audit-00002-maintainer-baseline.md#r4-and-t3-follow-up-compiler-floor-and-coverage-2026-12-31) | 2,103 default tests, 1,106 additional Compose cases and six sync cases. 26,076 to 29,182 of 31,473 mapped lines, 92.72% combined, 91.96% without conformance. Three mismatched function records during HTML export. Not a CI floor. |
| `.github/workflows/ci-rust.yml:17-28,74-77,600-608` | Example-only diffs miss both selectors. An always-reported result is not proof the gate ran. |
| `.github/dependabot.yml:8-9,34-35`, `docsite/video/samples/Cargo.toml:6` | Four lock roots; the video npm and sample Cargo roots need explicit ownership. The [input inventory](../audit/audit-00002-maintainer-baseline.cdx.json) is not a shipped binary inventory. |
| `crates/kiseri/src/query_builder/select_query_builder.rs:44-45,113` | A downstream `deny(unused_must_use)` probe silently discards a SELECT. No incorrect SQL was observed. |
| `.github/workflows/docker.yml:109-120,174-179`, `.github/workflows/release.yml:127,175-217` | Binary and metadata checks exist, but the final entrypoint and installed formula are not exercised before promotion. |
| `.agents/docs/shape.md:11,26` | The membership expression omits examples despite the examples row. |

## Decisions and boundaries

All choices below were adopted on 2026-12-31. Costs and rejected alternatives are part of the handoff.

| Choice | Reason and cost |
| --- | --- |
| Investigate C1 before changing timeouts or serializing CI | Serial execution is a measurement fallback, not a concurrency fix. Repeated trials cost time but distinguish fixture interference from product behavior. |
| Use matching LLVM tools, isolated profiles and a non-blocking coverage ratchet | Reject a fixed 100% target and a gate based on the provisional report. Require a regression test for each confirmed fix and a rationale for any comparable decline. |
| Keep default and integration coverage separate | The 99.20% test-selection estimate is not code coverage. Excluding conformance from the primary library metric prevents helper code masking regressions. |
| Keep Rust 1.90, current dependencies and driver boundaries | No evidence justifies an MSRV bump, forced duplicate unification, API normalization or a driver rewrite. Review requirements before changing packages. |
| Include examples in both CI selectors; smoke-test one in-memory example | Accept CI time for example changes. Do not run all examples indiscriminately; some require external services or files. |
| Use `#[must_use]` on `SelectQueryBuilder` only | One type attribute covers all methods returning the builder. Avoid hundreds of method annotations and unrelated builder changes. Consumers denying warnings can fail; schedule in the next minor release, not a patch. |
| Exercise native images and the installed formula before promotion | A binary check alone cannot detect packaging mistakes. The cost is native runner time. No release, tag, tap update or push to a registry as validation. |
| Extend dependency update coverage, not dependency versions | Keep current cadence and grouping. Accept additional update PRs; do not change lockfiles in the configuration commit. |

## Execution rules

1. At session start record `git status -sb`, `git rev-parse HEAD`, branch, tool versions, target and available services. Compare changes since `3cc5412` with the cited paths. Reuse valid evidence, never assume local `target/` or `/tmp` artifacts, containers, credentials or a particular runner still exist. Do not reconstruct secrets from reports.
2. Work only on granted phases. Default order is 1 through 11. Phase 2 needs phase 1's bounded protocol, phase 5 needs phase 2's file map, and phase 7 follows phase 6's diagnostic change. Phases 3, 4 and 9 are independent. Phase 8 needs a stable workload, not a coverage build. Close with 10 and 11. Never mix experiments, product fixes and release changes in a single commit.
3. Before each change, capture the failing check or missing evidence. Record command, revision, features, exit status, cases, exclusions and a sanitized result. Update issue status and phase note with evidence and commit hash as work lands. If only a measurement is warranted, commit its durable conclusion, not raw binaries, local paths, logs or an empty change.
4. On a new failure, isolate the smallest reproducer. A new product defect, dependency, feature, public API beyond M5, SQL difference, migration behavior change or external action outside the grant requires a separate decision. Preserve unrelated work. Do not silently widen the repair scope or lower a gate to make it pass.
5. Use the existing `maintainer-audit` checklist and `agent-docs` ledger conventions. For Rust work apply `rust-verify-harden`. Check Kysely at `5c32a230ee780f3392460da41f6b756d665b27f6` (`research/kysely.md:5`), not the website. Record actual divergences in `architecture.md` with the implementing change. Architecture references below apply only where named; tooling-only phases have no product decision dependency.
6. Only use authorized disposable services. Never print URLs, source credential files, remove shared data or stop a maintainer's stack. Separate paid or hosted runs from local validation. If a tool or service is missing, mark the affected check blocked and continue independent authorized work.

## Phases

### 1. Isolate Turso sync timing (C1)

**Agent:** `engineer`. **Read:** D75, `crates/kiseri-turso/tests/sync.rs:163-229`, `crates/kiseri-turso/src/turso_sync.rs:139`, `scripts/task-quality.just:46-75`.

- Preserve the distinction between the recipe's sync feature and workspace all-features. Use the pinned, checksum-verified local `tursodb` server, new loopback port, empty data directory and unique replicas per trial. Do not use Turso Cloud.
- First compare the six ignored sync cases with identical all-feature builds, instrumentation off/on and one/four test threads. Use `cargo test -p kiseri-turso --all-features --locked --test sync -- --ignored --test-threads=1` and the matching four-thread and instrumented variants. Hold the server version and test inputs constant. Run three trials per cell with a 120-second **group** limit. For failures, separate `a_pull_waits_for_an_open_write_to_finish` from the five peers. Log which case was active, elapsed time, completion of rollback and cleanup, not just overall status.
- Classify as reproduced, not reproduced or blocked. Preserve a bounded reproducer and follow-up issue if repeated. Do not change production timeouts or hide a failure behind a retry. If necessary, use successful isolated groups for provisional coverage only. A runtime fix needs separate scope and the real Turso suites.

**Exit:** 12 recorded group outcomes or named blockers, no surviving test server, and no timed-out profiles in phase 2. A non-reproduction is not a proven fix. **Commit:** `docs: record Turso sync timing controls`.

### 2. Make coverage reproducible (C2)

**Agent:** `tester` for measurement, `executor` for durable documentation. **Read:** `maintainer-audit/references/checklist.md`, T3. No architecture record required.

- Verify `rustc -Vv`, `cargo llvm-cov --version`, and `llvm-cov`/`llvm-profdata` from the exact pinned compiler's `llvm-tools-preview`. Do not substitute a different stable toolchain. If absent, request an isolated installation. Use a fresh `CARGO_LLVM_COV_TARGET_DIR` per measurement, with enough free space. Keep instrumented builds out of benchmarks.
- Run `cargo llvm-cov --workspace --all-features --locked --no-report`. Save the baseline using `cargo llvm-cov report --json --summary-only`. Add the applicable local integrations using the same binaries, feature set and isolated per-group profile directories. Do not combine `--no-report` and `--no-clean`. Merge only complete successful groups. Exclude Neon, timing tests and pooled migrations from the comparable measurement; label different selections separately.
- Generate JSON and HTML, check exporter stderr even on exit zero, compare file sets and mapped denominators. Repeat in a second fresh directory. If mismatches recur, identify affected records before trusting the affected metrics. Record line, function and region coverage, per-crate totals, primary total excluding conformance, and any denominator change. Never average crate percentages.
- Adopt report-only regression tracking first. Reference minimum/goal percentages: workspace excluding helpers 90/93, core 90/95, each driver 90/93, CLI 90/95, macros 85/90, functions 85/90, regions 85/90. These are planning targets, not assertions that all currently pass. No required CI check until two comparable clean exports agree, no unexplained profile warnings remain and enforcement is explicitly granted.

**Exit:** two comparable reports with identical mapped line sets and explained differences, or C2 remains open. Update audit and checklist with the reproducible invocation. **Commit:** `docs: establish comparable Rust coverage baselines`.

### 3. Select example changes and exercise a runnable example (M1)

**Agent:** `executor`. **Scope:** `.github/workflows/ci-rust.yml`, affected workflow documentation. No architecture record required.

- Compare both current path lists against `git ls-files 'examples/*/Cargo.toml'`. Demonstrate the missing match with one source path and one manifest. Include `examples/**` in the push filter and the equivalent `examples` pathspec in the PR comparison. Keep the unfiltered PR trigger and always-reported result.
- Run `cargo run --locked -p example-sqlite-basic` in the Rust gate. Assert successful execution and the ordered Harry then Hermione rows from `examples/sqlite-basic/src/main.rs:11-13,51-58` without comparing incidental terminal formatting. No external database.
- Validate workflow syntax with existing tooling. Simulate example-only, crate-only, root lockfile and documentation-only changes. Verify the first three select Rust; a root prose-only change does not run expensive jobs but still reports a result.

**Exit:** parity across both selectors and successful runtime smoke. **Commit:** `ci: check workspace example changes`.

### 4. Review dependencies and assign update ownership (M3)

**Agent:** `executor`. **Read:** `rules.md:49`, `deny.toml:2-50`, `.github/dependabot.yml:8-41`. No product architecture change.

- Reconcile the four current lock roots with parsed update configuration. Add npm `/docsite/video` and Cargo `/docsite/video/samples` without changing the root Cargo and `/docsite` rules. Preserve GitHub Actions coverage. Check each ecosystem/directory once, matching schedule and grouping, and verify zero lockfile diff.
- Regenerate the component inventory to a temporary file. Compare normalized ecosystem/name/version/origin tuples to the snapshot. Cover both pnpm documents and local composite actions. Separate dependencies used by consumers, CLI, tests, build scripts, native code and documentation. Explain additions and removals rather than treating the 1,159 snapshot count as a permanent invariant.
- Review all 34 baseline direct external package versions plus any new ones. For each record consumer, locked version, feature/default selection, actual use, license, MSRV evidence, maintenance source/date, rationale and disposition (keep, investigate, propose removal or update). Use `cargo tree -d`, inverse feature trees and locked source. Trace the 36 duplicate warnings to parent constraints. Do not classify missing MSRV as failure or accept an unused-package result with manifest errors. Keep upstream unknowns explicit.
- Keep the dependency review in a separate evidence commit from configuration. No automatic upgrades, forced version unification, new tooling dependencies or changes to approval policies.

**Exit:** four current roots covered exactly once, all direct packages accounted for, unresolved items linked. **Commits:** `ci(deps): cover video and sample dependencies`; `docs: record direct dependency decisions`.

### 5. Cover operation-node behavior (coverage follow-up)

**Agent:** `engineer`. **Read:** D13, D14, `crates/kiseri/src/operation_node/{operation_node_visitor,operation_node_transformer}.rs:27`, `crates/kiseri/tests/plugin.rs:29-225` and pinned upstream counterparts.

- Map uncovered dispatch arms to externally observable contracts. Start with the 373 visitor and 232 transformer uncovered lines, not a line quota. Inventory existing plugin tests before adding cases. Prefer existing integration suites; use module tests for private hooks, no visibility widening.
- Exercise dispatch by supported node kind, visit order, nested expressions, subqueries, CTEs and alias preservation. Check identity transformation and a targeted replacement that leaves unrelated nodes intact. Compare SQL and ordered parameters across relevant dialects; use existing fixtures and `tests/common/mod.rs:428-429`.
- Run `cargo test -p kiseri --locked --all-features --test plugin`, the changed targets and relevant SQL snapshots. Compare coverage on the same revision and workload before and after. Do not generate assertions for inert defaults just to hit a percentage. File a separate issue for unexpected semantics rather than changing SQL here.

**Exit:** mapping of tested contracts, remaining intentional gaps and measured delta. **Commit:** `test(core): exercise operation node traversal and transformation`.

### 6. Warn on discarded SELECT queries (M5)

**Agent:** `engineer`. **Read:** D13, D14, `crates/kiseri/src/query_builder/select_query_builder.rs:44-45,113`, `crates/kiseri/src/migration/migrator.rs:151-152` and audit M5.

- Reproduce the edition-2024 downstream fixture with `#![deny(unused_must_use)]`. Verify the discarded expression currently compiles and a discarded `Result` fails for that lint. Use a separate consumed-query fixture and an explicit `let _ = ...` control to exclude unrelated failures.
- Add type-level `#[must_use]` only to `SelectQueryBuilder`. Explain that building a query does not execute it. No method renaming, other builders, automatic execution, new API aliases or SQL changes. Record the Rust diagnostic distinction against pinned Kysely source. Treat the change conservatively as next-minor work (v0.11.0 from v0.10.0) and document the `Breaking:` impact on consumers denying warnings. Do not change the type's original introduction date or publish a release.
- Add a compile-fail regression with a matching positive control and explicitly check that the consumer failure names `unused_must_use`. Run `cargo test -p kiseri --locked --doc`, `cargo test -p kiseri --all-features --locked --test select`, affected dialect snapshots and the consumer fixtures. Update rustdoc, both locales and release notes in the same change. If consumers intentionally discard, document intent rather than suppressing the lint globally.

**Exit:** discarded statement diagnosed, consumed and explicitly discarded queries compile, SQL and parameters unchanged. **Commit:** `feat(core): warn on discarded SELECT queries`.

### 7. Classify advisory diagnostics and review controls

**Agent:** `engineer`. **Read:** D5, D13, D21, D59 and D67. Evidence only beyond the separately scoped M5 change.

- Reproduce `cargo clippy --workspace --lib --all-features --no-deps --locked --message-format=json -- -W clippy::pedantic -W clippy::nursery` on the pinned toolchain. Compare by lint, package and source location, not just the original 1,768 messages. Distinguish public misuse diagnostics, visibility, const candidates, documentation and async contracts. Check `future_not_send` against actual public bounds. Record enforce, selectively address or retain with rationale for each group. No blanket `allow`, `-D` promotion or auto-fix.
- Map established binding, quoting, raw SQL, URL masking, TLS defaults, timeout and release provenance policies to documented behavior and existing functional tests. Record evidence gaps separately from product defects. Do not collect secrets or use live credentials for this review.

**Exit:** totals reconcile with the captured run, each recommendation has evidence and an owner or a deferral condition. **Commit:** `docs: classify Rust diagnostics and control evidence`.

### 8. Establish performance and resource baselines

**Agent:** `tester`, with `engineer` for interpretation. **Read:** D39 and D67, `scripts/task-quality.just:137-141`, `crates/kiseri-{sqlite,postgres}/tests/bench.rs:82,22` respectively.

- Use a non-instrumented release build and an authorized disposable PostgreSQL target. Record CPU, memory, compiler, profile, database version, feature set and workload. Verify no coverage flags. Run `just bench` once to warm up and five measured times on the same host. Keep raw values, units, median and range separate for each scenario. Do not infer production throughput from a statement timing.
- With existing platform tools, record peak RSS of the workload process separately from compilation. Compare binary size only for matching release targets. For reliability, sample repeated acquire/query/release and cancellation/recovery in a bounded 15-minute local run, recording completed iterations, errors, timeouts and resource trends. Stop on unexpected growth or service instability. Record missing tools or unavailable fixtures rather than installing profilers or contacting hosted endpoints.

**Exit:** reproducible measurements with variance or explicit blockers, no speculative optimization or ungrounded performance budget. **Commit:** `docs: record database performance and resource baselines`.

### 9. Verify the packaged CLI before promotion (M2)

**Agent:** `engineer`. **Scope:** `.github/workflows/docker.yml`, `.github/workflows/release.yml`, existing packaging scripts. Read D10 and D12 for CLI behavior.

- Trace native build, digest creation, manifest promotion, archive checksums, formula rendering and tap update. Preserve current provenance, SBOM and syntax checks. Test each native image by its built immutable identity before manifest promotion. Compare `--version` against the intended release, exercising `packaging/docker/Dockerfile:32` rather than a host binary.
- On disposable macOS runners, verify the matching local archive digest and install a scratch copy of the rendered formula pointing only at that fixture. Exercise the installed command and formula test (`packaging/homebrew/kiseri.rb:10-34`). Never change the URL of the distributed formula. Wire the required results ahead of promotion, not after the tap update.
- Test an intentionally wrong expected version and mismatched fixture checksum without publishing. Both must block dependent promotion steps. Validate actual runner availability before changing job dependencies. If the environment cannot run native checks, mark M2 blocked, not passed.

**Rollback:** revert only the workflow change on the work branch, preserve prior checks and withhold promotion pending review. Do not retag or delete published artifacts. **Commit:** `ci(release): verify the packaged CLI before promotion`.

### 10. Synchronize documentation (M4)

**Agent:** `executor`. Match `.agents/docs/shape.md:11,26` to both workspace globs in `Cargo.toml:3`. Compare `cargo metadata --no-deps --locked --format-version 1` with the map. Reconcile CI descriptions, `CONTRIBUTING.md`, examples and `docsite/docs/0.x/{en,id}` against landed behavior. Review homepage, comparison page and release notes only where they make affected claims. Run every changed Rust snippet and `node docsite/scripts/check-locales.mjs`. User-visible docs must already accompany the change they describe; this sweep is not a reason to defer them. Update agent references and index. **Commit:** `docs: align workspace and maintainer verification guidance`.

### 11. Final validation, ledger and handover

**Agent:** `tester` for gates, `executor` for closeout. Check the matrix below, run `just verify` once on the review-ready tree, and rerun only for subsequent changes. For docs-only work use `just format-check`. Review `git status --short` and `git diff --check`. Record failed and skipped checks by name; never turn missing evidence into a pass.

Update issues, audit, plan and index with verified outcomes and commit references. Write a handover with branch, HEAD, pending decisions, remaining risks, next authorized step and exact commands. Preserve the baseline and append dated follow-ups. Archive only completed records. An interrupted or blocked phase remains open. No merge or release. **Commit:** `docs: record maintainer verification results and handover`.

## Test matrix and stop conditions

| Change | Required positive evidence | Negative case or stop |
| --- | --- | --- |
| C1 and C2 | Controlled sync matrix, isolated profiles, comparable JSON and HTML | Timeout or mismatched functions remain visible; no blocking threshold |
| M1 | Example source and manifest both select Rust; ordered in-memory rows | Docs-only PR keeps required result without expensive jobs |
| M3 | Each current root and direct external dependency accounted for | Duplicate coverage, lock drift or incomplete metadata is not success |
| Core traversal | Identity, targeted transformation, nesting and dialect snapshots | No unrelated node, SQL or parameter changes |
| M5 | Consumed and explicit-discard controls compile | Discarded SELECT fails specifically for `unused_must_use` |
| Rust and performance | Pinned diagnostic groups, comparable raw measurements | Do not compare instrumented timing with release timing |
| M2 E2E | Native image and installed formula report expected version | Wrong version or archive mismatch blocks promotion without real publication |
| Database regression | Reuse unchanged evidence. For driver, executor or migrator changes run affected real `just test-*` suites before commit | Keep direct and pooled PostgreSQL separate. Do not force pooled migrations. Hosted Neon needs explicit authorization. |
| M4 and final | Workspace map matches Cargo, locale parity, linked evidence and final gates | No unverified closure or unrelated files |

## Out of scope

No phase execution in the planning session. No dependency upgrades, blanket lint or coverage gate, new crate, general builder redesign, database protocol change, unsupported security claims, production traffic, release, tag, registry publication or merge. Local generated reports and temporary toolchain directories are not deliverables for Git.
