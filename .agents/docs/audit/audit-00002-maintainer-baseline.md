---
title: "Audit: Kiseri maintainer baseline"
status: draft
created_at: 2026-12-31T06:20:51+07:00
updated_at: 2027-01-01T16:42:22+07:00
completed_at: null
scope:
    type: system
    feature: null
    paths: [crates, examples, scripts, .github, packaging, docsite]
    exclusions: [vulnerability discovery, exploit testing, shared infrastructure, publication]
stack:
    languages: [Rust, JavaScript, TypeScript]
    frameworks: [Cargo, Rspress]
    datastores: [SQLite, DuckDB, Turso, libSQL, PostgreSQL, MySQL, MariaDB, MSSQL, ClickHouse]
repo:
    branch: feat/maintainer-audit
    commit: 3cc5412aabf12d539f67fa1f7311047f6afc278052ebfe91d60ec8c05b6b6ee1
    working_tree_clean: true
environment:
    executed: [check, clippy, nextest, doctests, rustdoc, cargo-hack, cargo-tree, metadata, deny-bans-licenses-sources, consumer-probe, locale-check, compose-integration, neon, turso-sync, MSRV, coverage, release-benchmarks]
    not_run: [race-detector, advisory-scan, secret-scan]
baseline:
    build: pass
    tests: pass
    lint: pass
    dependency_scan: not_run
    secret_scan: not_run
    race_detector: not_run
findings:
    total: 5
    by_severity: { critical: 0, high: 0, medium: 2, low: 3, info: 0 }
    by_status: { open: 0, fixed: 5, deferred: 0, wont_fix: 0, false_positive: 0 }
    verified: 5
    unverified: 0
cleanup_candidates: 0
optimization_opportunities: 0
open_questions: 0
tests_added: 6
standards: [Rust API Guidelines, CycloneDX, OpenSSF, SLSA]
generated_by: maintainer-audit
---

# Kiseri v0.10.0 maintainer baseline

## Executive summary

The local Rust gates, seven Compose recipes, local Turso sync and live Neon checks passed. Of 1,142 cases ignored in the initial run, the successful recipes selected an estimated 1,116 distinct cases. **Insufficient evidence for a production or v1.0 sign-off.** All eight Rust 1.90 checks passed on Apple Silicon. Instrumented line coverage rose from 82.85% to 92.72% with local integrations. The measurement has two caveats below. Performance comparisons and a comprehensive dependency maintenance review remain outstanding. This is an engineering and defensive-control baseline, not a vulnerability assessment or certification. Counts below apply only to observed findings.

Start with the CI selectors. An example-only change can receive a successful Rust result without running the workspace gate. Next verify that the actual release packages can start. No broken release or incorrect SQL was demonstrated. No repair was applied.

[Component inventory](audit-00002-maintainer-baseline.cdx.json) · [Issue rollup](../archive/issue-00016-maintainer-baseline.md) · [Repair plan](../archive/plan-00025-maintainer-checks.md)

## Findings

**Update, 2026-12-31:** M1, M3, M4 and M5 are fixed. M2 was closed on 2027-01-01, after the first hosted image build. The section "Plan-00025 execution follow-ups" at the end has the evidence. The text below is the baseline as it was found.

All five are open with high confidence in the observed behavior. Severity reflects impact, not implementation cost. Verification means a local probe or a comparison of the named tracked inputs, not a hosted CI run.

| ID | Priority | Severity | Effort | Observation and impact |
| --- | --- | --- | --- | --- |
| M1 | P1 | Medium | S | CI can skip the 16 example members when only examples change. Broken examples can reach users. |
| M2 | P2 | Medium | M | Release checks do not exercise the final image entrypoint or install the formula. Packaging regressions may only surface after release. |
| M3 | P2 | Low | S | Two independent video dependency roots lack explicit update coverage. Maintainers cannot infer coverage from the main lockfiles. |
| M5 | P2 | Low | S | Discarding a SELECT builder silently does nothing, even with the standard unused-result lint denied. |
| M4 | P3 | Low | XS | The workspace map understates the scope of workspace commands. |

### M1. Example-only changes

Compare `Cargo.toml:3` and `git ls-files 'examples/*/Cargo.toml'` with `.github/workflows/ci-rust.yml:17-28,74-77`. Both selectors omit `examples`. The gate requires `rust == 'true'` at line 84; the result at lines 600-608 checks failure and cancellation, not skipped jobs. `crates/kiseri-cli/tests/rust_migrations.rs:18-20,61` explicitly builds a runner when tests run, so it would be wrong to say no example is ever exercised. Match both selectors and verify example-only, crate-only and docs-only paths. Add a runtime check for `examples/sqlite-basic/src/main.rs:11-13,51-58`; the local run printed Harry and Hermione in ID order.

### M2. Artifact checks

`.github/workflows/docker.yml:109-120,174-179` pushes by digest, attaches provenance and an SBOM, then creates and inspects a manifest. There is no invocation of `packaging/docker/Dockerfile:32` in that workflow. `.github/workflows/release.yml:127,175-185` checks a built binary and syntax-checks the formula, not the installed binary. Check versions on native images and a disposable formula installation before promotion. Acceptance: a mismatched expected version stops promotion. The gap is in validation, not proof that installation fails.

### M3. Update roots

Compare `git ls-files '*Cargo.lock' '*pnpm-lock.yaml' '*package-lock.json'` with `.github/dependabot.yml:8-9,34-35`. Cargo `/` and npm `/docsite` are explicit. `docsite/video/package-lock.json` has its own root; `docsite/video/samples/Cargo.toml:6` declares a separate workspace. Assign each root explicitly and verify each is covered once. Actual hosted update history was not inspected.

### M5. Discarded query

`crates/kiseri/src/query_builder/select_query_builder.rs:44-45,113` defines a consuming builder without a must-use diagnostic. Compare `crates/kiseri/src/migration/migrator.rs:151-152`. In a fresh edition-2024 consumer with a path dependency on `crates/kiseri`, `cargo check --offline` accepted the following with exit 0:

```rust
#![deny(unused_must_use)]
pub fn discarded(db: &kiseri::Kiseri) {
    db.select_from("wizard").select("id");
}
```

Adding `Result::<(), ()>::Ok(());` inside the function failed with exit 101 for the expected lint, confirming the control. The fixture resolved its own dependencies. No query executes in this example. Owner decision (2026-12-31): annotate the SELECT builder type only. This affects consumers denying warnings. Plan-00025 phase 6 requires separate discarded and consumed controls and unchanged SQL. Implementation is deferred to a later session.

### M4. Workspace documentation

`.agents/docs/shape.md:11` shows only `crates/*`; line 26 describes the examples as members. `Cargo.toml:3` and metadata agree on both globs. Replace the stale expression and verify the map against all 28 members.

## Rust and runtime evidence

B1: clean initial checkout, Apple Silicon macOS, rustc and Cargo 1.100.0, edition 2024, MSRV 1.90. B2: all 12 crates and 16 examples inherit workspace lints, including `unsafe_code = "forbid"` (`Cargo.toml:15-19`). No assertion about dependency internals follows from this. The previous [whole-system review](audit-00001-whole-system.md) used a different revision and scope; no comparable previous component snapshot was identified. Existing issue-00002 and issue-00014 are not new findings or revalidated fixes.

R1 and T1: this table preserves the initial locked, offline Cargo run. `cargo nextest list` attributed the ignored cases. Doctests are separate. The T2 refresh below supersedes the initial server coverage, not the baseline counts.

| Crate | Passed | Ignored | Review notes |
| --- | ---: | ---: | --- |
| kiseri | 847 | 0 | SQL text and parameters asserted separately in `crates/kiseri/tests/common/mod.rs:428-429`; M5 is a consumer diagnostic. |
| kiseri-cli | 281 | 35 | Entry point at `src/main.rs:5`; includes runner integration, not a package-install check. |
| kiseri-macros | 24 | 0 | `src/lib.rs:41-45` turns parse errors into compiler diagnostics. |
| kiseri-conformance | n/a | n/a | `src/lib.rs:19-21` generates tests counted under drivers, not another suite to add. |
| kiseri-sqlite | 180 | 1 | Embedded behavior plus the in-memory example; timing excluded. |
| kiseri-duckdb | 205 | 0 | Embedded tests include timeout boundaries (`tests/connection.rs:52`). |
| kiseri-turso | 290 | 6 | In-memory and file conformance; sync service not provisioned. |
| kiseri-libsql | 24 | 132 | Server suite covered in T2. |
| kiseri-postgres | 42 | 426 | Direct and pooled suites covered in T2 with the exclusions below. |
| kiseri-mysql | 93 | 265 | Both MySQL and MariaDB covered in T2. |
| kiseri-mssql | 70 | 143 | Server suite covered in T2. |
| kiseri-clickhouse | 47 | 134 | Server suite covered in T2. |
| Total | 2103 | 1142 | All executed nextest cases passed. |

- Passed: `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo nextest run --workspace --all-features`, `cargo test --workspace --all-features --doc` (145 passed), `cargo doc --workspace --no-deps --all-features` with warnings denied and `cargo run -p example-sqlite-basic`.
- R2 partial: non-gating `cargo clippy --workspace --lib --all-features --no-deps -- -W clippy::pedantic -W clippy::nursery` emitted 1,768 compiler messages, including 318 `redundant_pub_crate`, 254 `return_self_not_must_use` and 197 `must_use_candidate`. These are not defect counts. Only M5 was promoted after a consumer probe. No blanket lint promotion or automated rewrite.
- R3 partial: `crates/kiseri/src/driver/mod.rs:24,143-148,175` expresses boxed Send futures and connection ownership. `crates/kiseri/src/migration/migrator.rs:209-210,273` delegates to a shared operation path. SQLite exposes `acquire_timeout` on the driver (`src/driver.rs:90`); DuckDB and Turso offer builders (`src/driver.rs:111,109` respectively). Different configuration surfaces alone do not justify a breaking change. No full Kysely or SemVer comparison.
- R4 partial: `cargo hack check --workspace --each-feature --locked --offline` passed 94 checks. This is not every feature combination. The separate MSRV matrix below verifies the compiler floor on the host target only.

### T2. Compose refresh, 2026-12-31

Same `3cc5412` product tree, with local audit artifacts present. All seven services were healthy before and after. Published loopback ports matched the local test defaults. No `.env` was written. Ran `just test-<service> --locked` with offline Cargo and four test threads, using the existing stack. The direct PostgreSQL suite finished before the pooled one. Each recipe exited zero with zero failed or ignored cases in its selected set.

| Recipe | Image tag | Passed executions | Previously ignored cases selected | Filtered executions |
| --- | --- | ---: | ---: | ---: |
| `test-pg` | `18-trixie` | 640 | 313 | 148 |
| `test-pgbouncer` | `v1.26.2-p0` | 103 | 103 | 303 |
| `test-mysql` | `8.4` | 238 | 143 | 130 |
| `test-mariadb` | `11.4` | 130 | 130 | 4 |
| `test-mssql` | `2022-latest` | 219 | 147 | 0 |
| `test-clickhouse` | `26.8` | 189 | 139 | 0 |
| `test-libsql` | `ebdb7b6` | 159 | 132 | 0 |
| Total | | 1678 | 1107 | 585 |

Do not add 1,678 to the baseline: recipes repeat non-ignored tests and include doctests. Reconciled the initial `cargo nextest list --workspace --all-features --locked --offline --message-format json` inventory against the package, target, positive and skip filters from `just --dry-run` (`scripts/task-quality.just:79-93,111-135`). Identity is package, binary and full case name. The seven previously ignored selections were disjoint. This is a selector-based estimate of **3,210 of 3,245** distinct baseline cases exercised, not a merged per-test trace or line coverage.

Immediately after Compose, 35 cases remained:

- 25 PgBouncer migration cases excluded by design (`scripts/task-quality.just:89-93`): a transaction pooler cannot hold the migration lock. Use direct PostgreSQL for migrations. The 103 pooled passes cover 94 conformance cases, eight transaction-pooler cases and one CLI case.
- Six Turso sync cases require the separate server in `scripts/task-quality.just:46-75`, not the Compose libSQL service. Three Neon cases require separate hosted endpoints (`scripts/task-quality.just:98`). Neither was provisioned.
- One SQLite timing case is opt-in. `test-pg` includes the PostgreSQL timing case in a debug test run; that does not substitute for a controlled release benchmark.

No new failing behavior or repair item arose. This run covers the listed local images, not other versions, managed deployments, longevity under load or every historical issue.

### T2 follow-up: Turso sync and Neon, 2026-12-31 17:45 +07:00

Same product revision `3cc5412`. Both commands exited zero. No new repair item.

| Command | Passed | Failed | Newly exercised baseline cases |
| --- | ---: | ---: | ---: |
| `just test-turso-sync --locked` | 10 | 0 | 6 |
| `just test-neon --locked` | 3 | 0 | 3 |

Turso: the recipe verified and launched the pinned `tursodb` CLI 0.9.0-pre.9 on loopback with temporary data (`scripts/task-quality.just:46-75`). The six sync cases covered replica bootstrap, subsequent pulls, last-push behavior, statistics and checkpointing, waiting for a writer, timeout recovery and an unbounded wait (`crates/kiseri-turso/tests/sync.rs:98-251`). Four non-ignored cases repeated. This was not a Turso Cloud test or a test of the globally installed engine.

Neon: `NEON_ENV_FILE=.env.neon` selected the authorized pooled and direct endpoints. The CLI checked SQL and migration status on both and refused pooled execution (`crates/kiseri-cli/tests/neon.rs:96-111`). The driver checked queries, streaming, cancellation, direct migration and reset, pooled refusal and status, and certificate name mismatch rejection (`crates/kiseri-postgres/tests/neon.rs:47-195`). The test removed its unique schema. Three non-live CLI cases were filtered, not failures.

Estimated distinct baseline cases exercised: 3,210 + 6 + 3 = **3,219 of 3,245 (99.20%)**. The remaining 26 are the 25 intentionally excluded pooled migration cases and one SQLite timing case. This is test selection, not code coverage.

### R4 and T3 follow-up: compiler floor and coverage, 2026-12-31

Revision `3cc5412`, `aarch64-apple-darwin`. The eight locked `cargo check` invocations from `.github/workflows/ci-rust.yml:165-191` passed with rustc 1.90.0 (`1159e78c4`) and Cargo 1.90.0 in a temporary Rustup home and target directory. One workspace check covered all targets and all features. MySQL, MSSQL and ClickHouse each passed default and no-default checks; DuckDB passed its dialect-only check. This was compilation, not a test run on 1.90, a Linux run or a guarantee about a future lockfile. The repository pin remains 1.100.0.

Coverage used rustc 1.100.0, `cargo-llvm-cov` 0.8.7 and LLVM 23 tools from the installed stable toolchain. Start with an empty dedicated coverage target and `cargo llvm-cov --workspace --all-features --locked --no-report`. Save `cargo llvm-cov report --json --summary-only` before adding integration profiles. Only completed passing groups contributed to the final report. The same 207 mapped `crates/*/src` files contributed 31,473 executable lines in both runs. The denominator is LLVM's mapped source, not every physical line. No doctests, hosted Neon, timing tests or pooled migrations were added to the instrumented run. Earlier Neon passes do not count here.

| Selection | Tests added | Covered lines | Line coverage |
| --- | ---: | ---: | ---: |
| Default test selection, all features | 2103 | 26076 | 82.85% |
| Compose integrations, excluding both timing cases | 1106 | 29074 | 92.38% |
| Turso sync, serial and isolated | 6 | 29182 | 92.72% |

Final function coverage: 4,527/4,981 (90.89%). Region coverage: 35,904/39,218 (91.55%). Excluding the conformance helper crate, line coverage is 25,911/28,175 (91.96%). This is not branch coverage. The local, untracked outputs are `target/maintainer-coverage-3cc5412/html/index.html` and `target/maintainer-coverage-3cc5412/summary.json`.

| Crate | Default lines | Combined lines | Combined covered / mapped |
| --- | ---: | ---: | ---: |
| kiseri | 89.58% | 89.93% | 8921 / 9920 |
| kiseri-cli | 89.63% | 94.39% | 4462 / 4727 |
| kiseri-clickhouse | 73.35% | 94.31% | 1525 / 1617 |
| kiseri-conformance | 89.99% | 99.18% | 3271 / 3298 |
| kiseri-duckdb | 94.91% | 94.91% | 1435 / 1512 |
| kiseri-libsql | 59.31% | 90.97% | 816 / 897 |
| kiseri-macros | 89.83% | 89.83% | 839 / 934 |
| kiseri-mssql | 58.08% | 91.24% | 1739 / 1906 |
| kiseri-mysql | 71.83% | 91.51% | 2060 / 2251 |
| kiseri-postgres | 55.60% | 92.00% | 1863 / 2025 |
| kiseri-sqlite | 94.76% | 94.76% | 1012 / 1068 |
| kiseri-turso | 85.81% | 94.01% | 1239 / 1318 |

The largest remaining gaps are `crates/kiseri/src/operation_node/operation_node_visitor.rs:27` (373 uncovered lines) and `operation_node_transformer.rs:27` (232). Prioritize traversal and transformation contract tests over maximizing the percentage. A line gap alone is not a defect.

**Measurement limits.** The first combined run exceeded 420 seconds. Its partial profiles were set aside. Instrumented test binaries then ran grouped by package, separating direct and pooled PostgreSQL and isolating raw profiles per group. A four-thread Turso sync group exceeded 115 seconds with `a_pull_waits_for_an_open_write_to_finish` still running. The isolated case passed in 0.77 seconds and the other five passed serially. This does not establish the cause of either timeout. HTML generation also warned `3 functions have mismatched data`. Treat this as a provisional baseline, not a CI threshold. See [measurement follow-up](../archive/issue-00017-coverage-reproducibility.md).

## Dependencies and defensive controls

D1–D2: 1,159 unique ecosystem/name/version entries in the input inventory. Two generations compared equal as JSON. Counts below overlap across sources. Inventory is not a list of what a consumer links or what ships in a binary. No external schema validator was used.

| Source | Records and reconciliation |
| --- | --- |
| `Cargo.lock` | 529 resolved packages: 28 local, 501 external including 34 direct package versions. Of 116 external dependency declarations across members, 44 are optional normal edges and 29 are dev edges. |
| `docsite/video/samples/Cargo.lock` | 51 packages: 9 local and 42 external, all external versions already present in the main set. |
| `docsite/pnpm-lock.yaml`, `docsite/video/package-lock.json` | 17 pnpm manager entries, 254 docsite entries, 383 installed npm paths excluding the root; 626 unique npm name/version pairs. |
| Workflows and local actions | 54 external uses, 17 distinct action/ref pairs, six tool names without a version in the `tool:` selector. Not a recursive inventory of hosted runners or shell downloads. |
| `compose.yaml`, `packaging/docker/Dockerfile:7-23` | Seven service defaults and two build/runtime image references. Tags are defaults, not resolved digests or OS package inventories. |

D3 partial: `cargo deny --offline check bans licenses sources` passed for the configured graph (`deny.toml:2-10,26-50`), with 36 duplicate warnings. The advisory policy has two documented exceptions (`deny.toml:13-23`); their current upstream status was not checked. This was not a full `cargo deny check` or `just verify`. The policy does not cover npm licenses. `cargo tree -d` showed `base64` 0.21 via libSQL, 0.22 via MySQL/Turso and 0.23 via Arrow/Postgres. Do not force unification across incompatible requirements.

D4 partial: core without defaults has only `futures-core`, `sha2` and `thiserror` as direct normal dependencies. Macros use `proc-macro2`, `quote` and `syn`. All shared declarations are referenced by member manifests. `cargo machete` reported manifest handling errors despite exiting zero, so unused-dependency status is inconclusive. Metadata identified 77 custom-build targets, 41 proc macros, nine `links` declarations and 116 external packages without declared MSRV. No declared value exceeded 1.90. `links` is not a native-library count. Upstream maintenance, source-level use, licenses outside Cargo, dependency unsafe usage, latest versions, target-specific linkage and build cost were not reviewed package by package.

S1–S2 partial: parameter ownership and typed placeholders at `crates/kiseri/src/query_compiler/default_query_compiler.rs:684-688`; identifier hook at line 338. Functional tests at `crates/kiseri/tests/execute.rs:509,531,563` distinguish values, raw statements and identifiers. CLI masking has a named test at `crates/kiseri-cli/src/url.rs:649`. Disclosure guidance exists at `.github/SECURITY.md:7`. Image provenance and SBOM requests are configured at `.github/workflows/docker.yml:119-120`. These observations do not attest to all TLS, logging, permission or release behaviors. No OpenSSF score, SLSA level or security clearance is assigned.

## Readiness scorecard and limits

| Dimension | Weight | Evidence still needed |
| --- | ---: | --- |
| Correctness | 20 | T1, all seven Compose recipes, live Neon and local Turso sync passed. |
| Defensive controls | 15 | S1–S2 partial; verify deployed policy and artifact attestations with maintainers. |
| Rust practices | 15 | Host MSRV matrix passed; R2–R4 still lack full API and feature-combination evidence. |
| Dependency governance | 15 | D1–D4 inventory and policy checks; resolve M3 and upstream evidence gaps. |
| Reliability | 10 | T2 passed locally and on the tested Neon endpoints. Long-running load and other deployments remain unmeasured. |
| Architecture | 10 | B2 graph reviewed; no exhaustive source review or parity proof. |
| Testing | 5 | T1 passed locally; M1 and M2 outstanding. Confirm coverage reproducibility before enforcing thresholds. |
| Performance | 5 | Performance not measured; timing tests at `crates/kiseri-{sqlite,postgres}/tests/bench.rs:82,22` are opt-in. |
| API and developer experience | 5 | M5 and M4 open. H1: locale checker passed, not a full content or video review. |

No aggregate score: unmeasured areas cannot be scored as passes. T2 covered the selected integrations. T3 still needs a comparable performance workload and coverage follow-up. H2: findings mapped to pending phases; no package updates, database provisioning, changes to product code or publication. Revisit the sign-off only after recording the missing evidence.

## Plan-00025 execution follow-ups

The sections above stay as recorded at `3cc5412`. Each entry below is dated and names its own revision.

### C1. Turso sync timing, 2026-12-31

Revision `b7cca5a` (no product change since `3cc5412`), `aarch64-apple-darwin`, rustc 1.100.0, 10 cores, `tursodb` 0.9.0-pre.9 from the checksum-verified recipe cache. Each trial had a new loopback port, an empty data directory and new replicas, and ran the six ignored cases of the all-feature `sync` binary. The instrumented build adds only `-C instrument-coverage`.

| Build | Threads | Trials | Result | Group seconds |
| --- | ---: | ---: | --- | --- |
| Plain | 1 | 3 | 6/6 each | 3.87, 2.75, 2.71 |
| Plain | 4 | 3 | 6/6 each | 0.96, 0.95, 1.03 |
| Instrumented | 1 | 3 | 6/6 each | 3.70, 2.60, 2.63 |
| Instrumented | 4 | 3 | 6/6 each | 0.96, 0.95, 0.96 |

No timeout in the 12 groups. All rollbacks completed, no replica directory was left and every server was stopped. `a_pull_waits_for_an_open_write_to_finish` ended within 1 second of the group start in each four-thread group.

Three trials per cell cannot show a rare hang, so more four-thread groups followed:

| Probe | Groups | Hangs | Stuck cases |
| --- | ---: | ---: | --- |
| Instrumented, idle host, 60 s limit | 60 | 1 | `a_pull_that_waits_too_long_...`, `a_second_replica_bootstraps_...` |
| Instrumented, 16 busy processes, 60 s limit | 60 | 1 | `a_pull_timeout_too_large_...` |
| Plain, 12 s limit | 502 | 1 | `a_pull_waits_for_an_open_write_to_finish`, `a_pull_that_waits_too_long_...` |
| Plain, `block_on` with a wake flag and a 5 s park limit | 503 | 1 stall, then passed | not recorded |

**Classification: reproduced, about one group in 280. Not caused by instrumentation, the server or an open write.** In both sampled hangs the stuck threads were parked inside `TursoDriver::builder(..).build()`, the first bootstrap, and the engine's I/O thread was idle. In the plain hang the server answered a new request and no client connection was open. The last probe is the direct evidence: the waker had been called while the thread still slept, and one more poll completed the test. The `block_on` helper keeps no flag of its own, so any other `park` on the thread can consume its token. The code that consumed it was not identified. See [issue-00018](../archive/issue-00018-turso-lost-wakeup.md).

Bounded protocol for coverage: run the sync group alone against a new server with a 120-second group limit; on a timeout, discard the group's profiles, record it and start the whole group again in a new profile directory. Never merge a timed-out group.

### M1. Example selection and smoke run, 2026-12-31

Parent `0e777a9`. Before the change neither selector named `examples`, so no path under the 16 example crates matched. The simulation evaluates the push patterns and runs the unmodified `changes` script in a scratch repository with one changed file.

| Changed file | Push | Pull request |
| --- | --- | --- |
| `examples/sqlite-basic/src/main.rs` | selected | `rust=true` |
| `examples/sqlite-basic/Cargo.toml` | selected | `rust=true` |
| `crates/kiseri/src/lib.rs` | selected | `rust=true` |
| `Cargo.lock` | selected | `rust=true` |
| `README.md` | not selected | `rust=false` |
| `docsite/docs/0.x/en/index.md` | not selected | `rust=false` |

With `rust=false` the gate jobs are skipped and the `result` job still runs, because it has `if: always()`. The smoke step passed on the real example and failed on swapped rows and on a non-zero exit. `actionlint` (container, digest `b1934ee5f1c5`) reported nothing. No hosted run was observed.

### M3. Update ownership, 2026-12-31

Parent `b57b5b8`. Parsed `.github/dependabot.yml` against `git ls-files`: Cargo `/` and `/docsite/video/samples`, npm `/docsite` and `/docsite/video` are each covered once. GitHub Actions keeps `/` and `/.github/actions/setup-sdk-rust`. All entries share one schedule, cooldown and grouping. No lockfile changed. The regenerated inventory has the same 1,159 components as the snapshot, compared by type, purl, name, version and origin: nothing added, nothing removed. That run read both pnpm documents and the local composite action. No hosted Dependabot run was observed.

### D4. Direct dependency decisions, 2026-12-31

Parent `b056b8f`, `Cargo.lock` unchanged. Sources: `cargo metadata --locked --all-features`, `cargo tree -d`, the locked registry sources and the crates.io API on 2026-12-31. "Files" counts Rust files in the consuming members that name the crate, which shows use, not how much is used. Consumer names omit the `kiseri-` prefix. Dates are the release of the locked version, then the newest version if it differs. All 34 direct packages are used. None is proposed for removal, and nothing was upgraded.

| Package | Consumers | Features | Use | License | MSRV | Released / newest | Decision |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `async-io` 2.7.0 | normal (optional): postgres | defaults | smol runtime: sockets and timers (5 files) | Apache-2.0 OR MIT | 1.85 | 2026-12-18 / same | keep |
| `async-net` 2.0.0 | normal (optional): postgres | defaults | smol runtime: TCP and Unix sockets. Oldest release here; small wrapper over `async-io` (1 files) | Apache-2.0 OR MIT | 1.63 | 2023-10-29 / same | keep; check again when `async-io` 3 appears |
| `clap` 4.6.10 | normal: cli | no defaults + `derive`, `error-context`, `help`, `std`, `suggestions`, `usage` | CLI arguments (6 files) | MIT OR Apache-2.0 | 1.85 | 2026-11-24 / same | keep |
| `clap_complete` 4.6.12 | normal: cli | defaults | CLI shell completions (2 files) | MIT OR Apache-2.0 | 1.85 | 2026-11-16 / same | keep |
| `clickhouse` 0.15.3 | normal (optional): clickhouse | no defaults + `rustls-tls-ring`, `rustls-tls-webpki-roots` | ClickHouse client; exact pin for its MSRV (9 files) | MIT OR Apache-2.0 | 1.89.0 | 2026-10-13 / same | keep |
| `deadpool` 0.13.1 | normal (optional): mssql, mysql, postgres | no defaults + `managed` | connection pool of three drivers (15 files) | MIT OR Apache-2.0 | 1.85 | 2026-08-26 / same | keep |
| `duckdb` 1.20001.0 | normal (optional): duckdb | no defaults + `bundled`, `json` | engine and client; the version encodes the engine's (7 files) | MIT | 1.88 | 2026-11-20 / same | keep |
| `futures-core` 0.3.34 | normal: example-sqlite-streaming, kiseri, conformance, libsql, turso; normal (optional): 6 members; dev: clickhouse, mssql, mysql | defaults | `Stream` in public signatures (30 files) | MIT OR Apache-2.0 | 1.36 | 2026-08-11 / same | keep |
| `hyper` 0.14.32 | normal: libsql | no defaults + `client`, `tcp` | `HttpConnector` for `libsql`, on the 0.14 line it needs. Newest 0.14 release is this one; upstream works on 1.x (2 files) | MIT | not declared | 2024-12-16 / 1.13.1 | investigate with `libsql` ([issue-00009](../issues/issue-00009-cli-tls-connector-waits-for-libsql-hyper-1.md)) |
| `jiff` 1.1.1 | normal: example-sqlite-value-types, conformance; dev: 6 members; normal (optional): kiseri, clickhouse, duckdb, mssql, mysql | no defaults + `std` | date and time values (38 files) | Unlicense OR MIT | 1.85 | 2026-12-09 / same | keep |
| `libsql` 0.10.0 | normal: libsql | no defaults + `remote` | remote client. 0.10.1 adds `hyper` 1 and `rustls` 0.23 but still requires `hyper` 0.14 and `tonic` 0.11 (7 files) | MIT | not declared | 2026-10-13 / 0.10.1 | investigate 0.10.1 ([issue-00009](../issues/issue-00009-cli-tls-connector-waits-for-libsql-hyper-1.md)) |
| `mysql_async` 0.37.1 | normal (optional): mysql | no defaults + `minimal-rust` | MySQL client (10 files) | MIT OR Apache-2.0 | not declared | 2026-09-01 / same | keep ([issue-00011](../issues/issue-00011-mysql-async-ignores-verify-identity.md)) |
| `proc-macro2` 1.0.107 | normal: macros | defaults | macro tokens (4 files) | MIT OR Apache-2.0 | 1.71 | 2026-07-19 / 1.0.113 | keep; patch through Dependabot |
| `quote` 1.0.47 | normal: macros | defaults | macro output (4 files) | MIT OR Apache-2.0 | 1.71 | 2026-07-19 / same | keep |
| `rusqlite` 0.44.0 | normal (optional): sqlite | defaults + `bundled` | SQLite engine and client (5 files) | MIT | 1.89.0 | 2026-12-10 / same | keep |
| `rustls` 0.23.49 | normal (optional): cli, mysql, postgres | no defaults + `ring`, `std`, `tls12` | TLS with `ring` for two drivers and the CLI (7 files) | Apache-2.0 OR ISC OR MIT | 1.71 | 2026-12-11 / same | keep |
| `rustls-pki-types` 1.16.0 | normal (optional): cli | no defaults + `std` | reads `sslrootcert` PEM files (1 files) | MIT OR Apache-2.0 | 1.60 | 2026-11-10 / same | keep |
| `serde` 1.0.230 | normal: cli | no defaults + `derive`, `std` | CLI configuration (1 files) | MIT OR Apache-2.0 | 1.71 | 2026-12-08 / same | keep |
| `serde_json` 1.0.157 | normal: example-sqlite-value-types, cli, conformance; dev: 7 members; normal (optional): kiseri, clickhouse, mysql | no defaults + `std` | JSON values and CLI JSON output (33 files) | MIT OR Apache-2.0 | 1.71 | 2026-12-07 / 1.0.158 | keep; patch through Dependabot |
| `sha2` 0.11.3 | normal: kiseri | no defaults | migration checksums, a direct dependency of core (1 files) | MIT OR Apache-2.0 | 1.88 | 2026-11-30 / same | keep |
| `socket2` 0.6.7 | normal (optional): postgres | defaults + `all` | keepalive and user timeout (3 files) | MIT OR Apache-2.0 | 1.70 | 2026-12-11 / same | keep |
| `syn` 3.0.10 | normal: macros | no defaults + `derive`, `full`, `parsing`, `printing`, `proc-macro` | macro parsing (5 files) | MIT OR Apache-2.0 | 1.71 | 2026-11-09 / 3.0.14 | keep; patch through Dependabot |
| `thiserror` 2.0.24 | normal: kiseri | defaults | `kiseri::Error` (2 files) | MIT OR Apache-2.0 | 1.77 | 2026-12-23 / 2.0.28 | keep; patch through Dependabot |
| `tiberius` 0.13.0 | normal (optional): mssql | no defaults + `rustls`, `tds80` | SQL Server client; the only source of `aws-lc-rs` (7 files) | MIT/Apache-2.0 | 1.88 | 2026-09-25 / same | keep |
| `tokio` 1.55.0 | normal: 17 members; normal (optional): clickhouse, mssql, mysql, postgres, turso; dev: clickhouse, libsql, mssql, mysql, postgres | no defaults + `io-util`, `macros`, `net`, `rt`, `rt-multi-thread`, `sync`, `time` | runtime of the tokio drivers, CLI, tests and examples (71 files) | MIT | 1.85 | 2026-12-20 / 1.55.1 | keep; patch through Dependabot |
| `tokio-postgres` 0.7.19 | normal (optional): postgres | no defaults | Postgres client (14 files) | MIT OR Apache-2.0 | 1.85 | 2026-12-03 / same | keep |
| `tokio-postgres-rustls` 0.14.0 | normal (optional): cli, postgres | no defaults + `ring` | Postgres TLS connector (2 files) | MIT | not declared | 2026-05-21 / same | keep |
| `tokio-util` 0.7.20 | normal (optional): mssql | no defaults + `compat` | I/O trait adapter for `tiberius` (1 files) | MIT | 1.85 | 2026-10-09 / same | keep |
| `toml` 1.2.3 | normal: cli | no defaults + `parse`, `serde`, `std` | CLI configuration file (17 files) | MIT OR Apache-2.0 | 1.85 | 2026-11-25 / same | keep |
| `tracing` 0.1.45 | normal (optional): kiseri, mysql; normal: conformance | no defaults + `std` | query log events (13 files) | MIT | 1.71.0 | 2026-12-14 / same | keep |
| `turso` 0.9.0-pre.10 | normal: turso | no defaults | embedded engine; exact pre-release pin. Pre.11 to pre.13 followed on 2026-12-29 and 2026-12-30 (9 files) | MIT | not declared | 2026-12-14 / 0.9.0-pre.13 | investigate pre.13 ([issue-00018](../archive/issue-00018-turso-lost-wakeup.md) needs a rerun on it) |
| `uuid` 1.30.0 | normal: example-sqlite-value-types, conformance; dev: 8 members; normal (optional): kiseri, clickhouse | no defaults + `v4` | UUID values (44 files) | Apache-2.0 OR MIT | 1.89.0 | 2026-12-22 / 1.30.1 | keep; patch through Dependabot |
| `webpki-roots` 1.0.12 | normal (optional): cli, postgres | no defaults | Mozilla roots for `verify-full` (2 files) | CDLA-Permissive-2.0 | 1.71 | 2026-11-10 / same | keep |
| `zeroize` 1.9.2 | normal: turso | no defaults + `alloc` | wipes the encryption key (1 files) | Apache-2.0 OR MIT | 1.85 | 2026-11-17 / same | keep |

Unknown upstream: `hyper` 0.14, `libsql`, `mysql_async`, `tokio-postgres-rustls` and `turso` declare no MSRV. The workspace check on Rust 1.90 compiled the locked versions, which is the only evidence. Release dates show activity, not maintenance commitments; no upstream repository was reviewed for staffing or open advisories. `cargo machete` still reports manifest errors, so its zero exit is not used here.

**Duplicates.** `cargo deny` still reports 36. Each one follows from a version requirement of an upstream parent:

| Older line held by | Duplicated crates |
| --- | --- |
| `libsql` 0.10.0 (`hyper` 0.14, `libsql-hrana`, SQL parser) | `base64` 0.21, `http` 0.2, `http-body` 0.4, `hyper` 0.14, `phf` and `phf_shared` 0.11, `prost` and `prost-derive` 0.12, `socket2` 0.5, `thiserror` and `thiserror-impl` 1 |
| `mysql_async` (`mysql_common`) and `turso` | `base64` 0.22, `block-buffer`, `cpufeatures`, `crypto-common`, `digest`, `sha2` 0.10, `num-bigint` 0.4 |
| `turso` (`turso_core`, `bindgen`, `which`, `miette`) | `allocator-api2` 0.4, `linux-raw-sys` 0.4, `rustix` 0.38, `rustc-hash` 1, `shlex` 1, `strum` and `strum_macros` 0.26, `unicode-width` 0.1 |
| `duckdb` (`arrow`) | `foldhash` 0.1, `hashbrown` 0.15, `hashlink` 0.10 |
| `tokio-postgres` and `tokio-postgres-rustls` | `const-oid` 0.9, `fallible-iterator` 0.2 |
| Several parents at once | `getrandom`, `rand`, `rand_core`, `syn` 2, `windows-link`, `windows-sys` |

Kiseri's own requirements are on the newer line of each pair, except `hyper` 0.14, which `libsql` needs. Forcing one version would break a parent's requirement.

### M5. Discarded SELECT, 2026-12-31

Parent `8f2f6df`. An external edition-2024 crate with `#![deny(unused_must_use)]`, a path dependency on `crates/kiseri` and a copy of `Cargo.lock`:

| Consumer code | Before | After |
| --- | --- | --- |
| Consumed with `compile()`, and explicit `let _ =` | exit 0 | exit 0 |
| Discarded SELECT added | exit 0 | exit 101, "unused `SelectQueryBuilder` that must be used", lint `unused_must_use` |
| Discarded `Result` added (control) | exit 101 | exit 101 |

The same pair is in the type's rustdoc: a `compile_fail` example, which failed before the attribute because it compiled, and a positive control that passed in both runs. `compile_fail` cannot name the lint, so the consumer crate is the evidence for the name. After the change `cargo test -p kiseri --all-features --locked` passed 972 cases with doctests, including the SQL and parameter snapshots, and workspace Clippy with warnings denied reported nothing. No snapshot changed.

### R2. Advisory diagnostics, 2026-12-31

Revision `fb0315e`, rustc 1.100.0, the pedantic and nursery command of plan-00025 phase 7, exit 0. It emitted 1,716 diagnostics, against 1,768 at `3cc5412`. The whole difference is the M5 attribute: `return_self_not_must_use` fell from 254 to 211 and `must_use_candidate` from 197 to 188. The counts are compiler messages; 1,588 distinct lint and location pairs remain, because one line can carry several. Nothing is promoted to the gate, and no `allow` was added.

| Group | Count | Lints | Decision |
| --- | ---: | --- | --- |
| Discarded values | 399 | `return_self_not_must_use` 211, `must_use_candidate` 188 | Retain, except the SELECT type done in M5. Extending it to the insert, update and delete builders is a public decision. Owner: maintainer; trigger: a user report of a dropped write query. |
| Visibility | 318 | `redundant_pub_crate` 318 | Retain. It asks for `pub` inside private modules, against the crate rule that non-public items say `pub(crate)`; `unreachable_pub` is already denied. |
| Const candidates | 185 | `missing_const_for_fn` 185 | Retain. A public `const fn` is a promise that is hard to withdraw. Add one when a caller needs it. |
| Async contracts | 139 | `future_not_send` 133, `large_futures` 6 | Retain. All 133 `future_not_send` reports are in `kiseri-conformance`, a private test crate generic over its fixture. The public path uses `BoxFuture` and `BoxStream` with `Send` (`driver/mod.rs:24,29`), checked by `tests/execute.rs:480,719` and `tests/migrator_compile_only.rs:8`. `large_futures` (6, SQL Server) is a size hint; no measured cost. |
| Documentation | 438 | `doc_markdown` 156, `missing_errors_doc` 124, `missing_panics_doc` 120, `too_long_first_doc_paragraph` 38 | Selective. All 120 `missing_panics_doc` are test cases in the conformance crate. An `# Errors` section helps on the 124 public functions only where the errors are not obvious. Owner: maintainer; do it per item when its rustdoc changes. `doc_markdown` is mostly product names. |
| Numeric casts | 21 | `cast_possible_truncation` 10, `cast_possible_wrap` 6, `cast_precision_loss` 4, `cast_sign_loss` 1 | Retain. All 21 sites read: a range check, a protocol format or an algorithm bounds each value (examples: `kiseri-postgres/src/bind.rs:43-56`, `kiseri-duckdb/src/value.rs:175-183`, `migration/migrator.rs:650`). `kiseri-libsql/src/driver.rs:456` relies on the column count of one row. |
| Lock scope | 11 | `significant_drop_tightening` 8, `needless_collect` 3 | Retain. Read all eight lock sites: the timers hold the lock for their condition variable and drop it before waking, `FileClaim::take` needs check and insert under one lock, and the statement cache drops evicted values after the lock. |
| Debug and API shape | 31 | `missing_fields_in_debug` 4, `derive_partial_eq_without_eq` 6, `struct_excessive_bools` 6, `empty_enums` 1, `trivially_copy_pass_by_ref` 7, `needless_pass_by_value` 6, `ref_option` 1 | Retain. Fields left out of `Debug` are credentials on purpose. The rest are public or serialized shapes. |
| Style | 174 | `redundant_closure_for_method_calls` 41, `option_if_let_else` 28, `use_self` 21, `assert_is_empty` 17, `case_sensitive_file_extension_comparisons` 14, `single_match_else` 10, `too_many_lines` 7, `semicolon_if_nothing_returned` 6, `or_fun_call` 4, `unnecessary_wraps` 4, `format_push_string` 4, `match_same_arms` 4, `elidable_lifetime_names` 4, `items_after_statements` 3, `format_collect` 1, `wildcard_imports` 1, `branches_sharing_code` 1, `match_bool` 1, `literal_string_with_formatting_args` 1, `inconsistent_struct_constructor` 1, `nonminimal_bool` 1 | Retain. No effect on behavior; change with nearby edits only. |
| Total | 1716 | | |

### S1 and S2. Defensive controls and their tests, 2026-12-31

Read at `fb0315e`. This maps stated policy to existing functional tests. It is not a vulnerability review, and no credential was read.

| Control | Test evidence | Gap |
| --- | --- | --- |
| Values are bound | `crates/kiseri/tests/sql_injection.rs`, `tests/execute.rs:509`; conformance `text_with_quotes_and_unicode_is_bound` on every driver | none found |
| Identifiers are quoted | `tests/execute.rs:563`, `tests/sanitize_identifiers.rs`; CLI `session.rs:138` | none found |
| Raw SQL is explicit, one statement | `tests/execute.rs:531`; conformance `a_second_statement_in_one_query_is_rejected`; the scanner tests in the DuckDB, libSQL, Turso and MySQL drivers | SQL Server accepts a second raw statement by design; its raw SQL is documented as trusted text |
| URLs and secrets are masked | CLI `url.rs` tests, `context/tests.rs:362`, `runner.rs:249`, `guard.rs:125,150`, `root_cert.rs:143`; SQL Server `config.rs:250` | none found |
| TLS modes | CLI `tls.rs:252,321`; MySQL `pool.rs:363-379`; Neon `neon/tests.rs:69-90`; live certificate name rejection in `kiseri-postgres/tests/neon.rs` | Closed on 2026-12-31 for Postgres: see "Verified TLS" below. No suite connects MySQL or MariaDB with a trusted private CA. |
| Waits are bounded | driver timeout tests (`kiseri-duckdb/tests/connection.rs:52`), Turso pull timeout | Turso `build()` with sync has no timeout, so the hang of issue-00018 has no bound |
| Release provenance | `docker.yml:119-120` requests provenance and an SBOM; archives ship a `.sha256` | The archives and the formula have no signed attestation, and no job verifies the image's attestation |

The archive attestation needs an owner decision before work starts, because it adds a release step. It is not a product defect.

### T3. Performance and resources, 2026-12-31

Revision `8f648f2`. Apple M2 Pro, 10 cores, 16 GiB, on AC power, rustc 1.100.0. `cargo test --release --all-features --locked --test bench` as `just bench` builds it, without kache and without coverage flags (no `__llvm_prf` symbol in either binary). PostgreSQL 18.7 in the local Compose container over loopback, 512 MiB limit. One warm-up, then five measured runs. The desktop was in use, with a load average of 8 to 10, so treat the outliers as host noise. Times are microseconds per statement.

| Workload | Path | Median | Range | Raw |
| --- | --- | ---: | --- | --- |
| sqlite small text | driver | 3.36 | 3.31 to 3.47 | 3.47, 3.43, 3.36, 3.31, 3.35 |
| sqlite small text | rusqlite | 0.17 | 0.16 to 0.17 | 0.17, 0.16, 0.17, 0.16, 0.17 |
| sqlite small text | one clone | 0.02 | 0.02 to 0.02 | 0.02, 0.02, 0.02, 0.02, 0.02 |
| sqlite large text | driver | 52.52 | 51.6 to 53.16 | 52.56, 52.21, 51.6, 53.16, 52.52 |
| sqlite large text | rusqlite | 17.28 | 16.79 to 17.57 | 17.24, 17.57, 17.28, 17.41, 16.79 |
| sqlite large text | one clone | 17.08 | 16.64 to 17.49 | 17.49, 16.64, 17.08, 17.28, 16.91 |
| sqlite large blob | driver | 52.93 | 50.66 to 53.61 | 53.3, 52.53, 50.66, 53.61, 52.93 |
| sqlite large blob | rusqlite | 17.22 | 16.81 to 17.3 | 17.29, 17.04, 17.3, 16.81, 17.22 |
| sqlite large blob | one clone | 17.05 | 16.78 to 17.2 | 16.78, 17.2, 17.14, 17.05, 16.79 |
| postgres one statement | driver | 149.45 | 147.65 to 154.98 | 149.45, 147.65, 148.86, 154.98, 152.59 |
| postgres one statement | driver, cache off | 329.81 | 323.94 to 424.45 | 323.94, 325.5, 333.83, 424.45, 329.81 |
| postgres one statement | client, prepared each run | 355.33 | 318.36 to 779.84 | 318.36, 415.5, 326.41, 779.84, 355.33 |
| postgres one statement | client, prepared once | 142.78 | 140.38 to 335.82 | 142.78, 144.36, 140.38, 335.82, 142.39 |

"Large" is 1 MiB. SQLite runs in memory on the driver's own thread, so the driver column includes a thread hand-off. Two of the raw Postgres client values are more than twice their median; compare medians only. These are statement timings on one host, not throughput, and no budget is set from them.

Peak resident memory of the bench process, measured apart from compilation with `/usr/bin/time -l`: SQLite 8.2 to 12.4 MiB, Postgres 6.5 to 6.7 MiB. `kiseri --version` from the `dist` build: 5.2 MiB.

Binary size, `aarch64-apple-darwin`, `dist` profile, features `turso,libsql`: 29,458,384 bytes here against 29,458,512 bytes in the published v0.10.0 archive. No other target was compared.

**Fifteen-minute run.** A temporary release program used one Postgres pool of four connections and one in-memory SQLite driver. Five tasks repeated a query on Postgres and one on SQLite. Two tasks dropped a running `pg_sleep` after 20 ms and then queried again.

| Second | Resident KiB | Open files | Postgres queries | Cancel and recover | SQLite queries |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 30 | 6,912 | 13 | 46,814 | 2,247 | 13,009 |
| 330 | 6,112 | 13 | 590,128 | 26,202 | 153,064 |
| 630 | 6,080 | 16 | 1,147,663 | 51,325 | 299,095 |
| 900 | 6,160 | 14 | 1,608,481 | 72,789 | 431,065 |

No error, no wait over the 10-second limit, no growth in memory or files. In a separate 30-second run the server never held a cancelled statement for more than one second. Three seconds after the long run ended, one statement was still sleeping on the server; six shorter runs did not repeat it. The likely cause is the process exiting before its last cancel request was sent, since a process that ends cannot cancel. Not covered: other drivers, network faults, server restarts, longer runs.

### M2. Packaged CLI, 2026-12-31

Parent `255e780`. The `run` blocks below were extracted from the workflow files and executed unchanged. The macOS case used the arm64 `dist` build and a separate Homebrew clone with its own prefix, so the installed `kiseri` of this machine was not touched. The image was built locally from `packaging/docker/Dockerfile` for `linux/arm64`.

| Case | Result |
| --- | --- |
| Formula, matching archive and version | checksum, install, `--version` and `brew test` pass; the publishable formula keeps its GitHub URLs |
| Archive changed after its checksum | stops at the checksum step |
| Archive differs from the formula's checksum | `brew install` stops with "reports different checksum" |
| Expected 0.10.9, archive holds 0.10.0 | stops at the version check |
| Image, expected `v0.10.0` | passes through the image entrypoint |
| Image, expected `v0.10.9` | stops, so `merge` never tags |

Promotion order now: `publish`, and through it the tap push, and `crates` need `formula-check`; the image `merge` needs both platform builds, which include the run check. The image digest is pushed before it is tested, but it has no tag until `merge`. `actionlint` reported nothing. The runner labels are the ones the v0.10.0 release already used.

**Hosted run.** Manual run 52970231975 of `release.yml` on the branch, authorized by the owner, passed: four builds, the formula, and the install check on `macos-15` and `macos-15-intel`. The release, tap and crates.io jobs were skipped. The first attempt lost the arm64 build to a runner shortage, and only the failed jobs ran again.

**Not run:** the `linux/amd64` image and the image check on a hosted runner, so M2 stays open. Every run of `docker.yml` pushes to GHCR, so its first hosted proof is the next release.

### M4. Workspace map and documentation sweep, 2026-12-31

`Cargo.toml:3` and `cargo metadata --no-deps --locked` agree on 28 members, 12 crates and 16 examples, and `shape.md` now names both globs. The CI and release descriptions in `shape.md` changed with their workflows. `CONTRIBUTING.md` says which example CI runs. The query builder page in both languages and the release notes changed with M5. The homepage, the comparison page and `README.md` make no claim that these phases affect. No Rust snippet was added to the site. The locale check passed.

### C2. Reproducible coverage, 2026-12-31

Revision `98f2014`, Apple M2 Pro. rustc 1.100.0 and `llvm-tools-preview` 23.1.5 of the same 1.100.0 toolchain, installed in a separate `RUSTUP_HOME`; `cargo-llvm-cov` 0.8.7. Two full measurements, each in an empty target directory of about 8 GiB.

| Measure | Run 1 | Run 2 |
| --- | --- | --- |
| Default selection | 2,103 passed | 2,103 passed |
| Compose groups (Postgres 312, PgBouncer 103, MySQL 143, MariaDB 130, SQL Server 147, ClickHouse 139, libSQL 132) | 1,106 passed | 1,106 passed, Postgres on its second attempt |
| Turso sync group | 6 passed | 6 passed |
| Files and mapped lines | 207 files, 31,473 lines | same files, same mapped segments |
| Lines, combined | 29,182 (92.72%) | 29,182 (92.72%) |
| Lines without the conformance crate, the primary figure | 25,911 / 28,175 (91.96%) | same |
| Functions without conformance | 4,035 / 4,482 (90.03%) | same |
| Regions without conformance | 31,134 / 34,389 (90.53%) | 31,135 |

The default selection alone gave 26,076 lines (82.85%), 23,108 without conformance. Line figures per crate equal the table of the first measurement. The one-region difference comes from two timing branches: `kiseri-sqlite/src/driver.rs:471` ran only in run 1 and `worker.rs:186` only in run 2.

**The mismatch warning is explained.** Matching tools did not remove it, so the tool version was not the cause. `llvm-cov report -dump` names the three records: `InsertState::is_not_started`, `ChunkSender::try_send` and `InsertFormatted::try_send`, all in the registry crate `clickhouse` with hash `0x0`. That crate is outside the reported files, so no reported figure depends on them. The JSON export prints no warning, the HTML export does.

**One failure.** In run 2 the first Postgres attempt failed `tokio_runtime::conformance::ignore_query_lets_the_statement_finish` and took 126 seconds instead of 37. An LLVM export ran on the host at the same time. Its profiles were discarded and the whole group passed again. The case then passed 40 times alone and five times in the full suite. The failure text was not kept, so host load is only the likely cause.

Against the planning targets: above the minimum for the workspace (90), every driver (90), the CLI (90), macros (85), functions (85) and regions (85). Core is just below its 90, at 89.93%. These targets stay report-only; no CI check was added.

### Core traversal and transformation, 2026-12-31

Parent `a03b2cf`, no change under `crates/kiseri/src`. `crates/kiseri/tests/operation_node.rs` builds 27 statements through the public builders on the dialects that write them and checks these contracts:

| Contract | Check |
| --- | --- |
| The default transformer changes nothing | the tree it returns equals the input |
| A transformer reaches every child | each quoted name and each bound value changes, in the SQL and in parameter order, and no other text does |
| A visitor meets every child once | its names and values equal those of the SQL, as a multiset |
| Visit order | node fields, so `order by` comes before `where`, as in `visit_select_query` |
| A targeted change stays targeted | moving one table to a schema leaves aliases, references and a table with its own schema alone |
| Overriding stops the walk | an overridden method does not visit its children |

Four mutations that dropped one child each (`visit_having`, `visit_rename_constraint`, `transform_rename_constraint`, `transform_group_by_item`) all failed a test. No unexpected semantics were found.

Coverage of `cargo llvm-cov -p kiseri --all-features --locked`, the same source and tools with and without the new file, 853 and 847 cases:

| Scope | Before | After |
| --- | ---: | ---: |
| `operation_node_visitor.rs` | 246 / 619 | 548 / 619 |
| `operation_node_transformer.rs` | 520 / 758 | 718 / 758 |
| Core crate | 8,769 / 9,920 (88.40%) | 9,269 / 9,920 (93.44%) |

These core figures use the core tests alone, so compare them with each other and not with the 89.93% above, where the driver suites also ran.

Left uncovered on purpose: a raw root statement, which has no builder that compiles it (the executor tests run one); `explain`, end modifiers and other optional fields that the statements do not set; and leaf methods with an empty body.

### Final gate, 2026-12-31

`just verify` on `ab996a2` exited 0: format, check, Clippy with warnings denied, tests, doctests, documentation and the full `cargo deny check`, advisories included. Pull request 113 ran every database suite on the parent product tree with no failure, and its gate job ran the new example step. No driver, executor or migrator source changed in this plan, so the local database suites were not run again beyond the coverage groups.

Outstanding, by name: the hosted image check (M2) and signed attestations for the archives. The race detector and a secret scan were not run. No sign-off for production or 1.0 follows from this record. The lost wakeup is fixed separately ([issue-00018](../archive/issue-00018-turso-lost-wakeup.md)).

### Verified TLS, 2026-12-31

The owner chose to close the local TLS gap first. `crates/kiseri-cli/tests/postgres_tls.rs` runs the CLI against the Postgres server of `DATABASE_URL` through a proxy inside the test, which ends TLS with a certificate of a private authority made for the run.

| Server certificate | `verify-ca` | `verify-full` |
| --- | --- | --- |
| Signed by the `sslrootcert` authority, right host | connects | connects |
| Signed by it, another host | connects | refused, name not valid |
| Signed by it, expired | refused | refused |
| Signed by another authority, or no `sslrootcert` | refused | refused |

In each refusal the client sent nothing inside the connection, so no user name or password left it. Three mutations of `tls.rs` (no host check in `verify-full`, any error accepted in `verify-ca`, `sslrootcert` ignored) each failed a test. No defect was found. The tests ran with OpenSSL 4.1 and LibreSSL 3.3; the certificate commands also ran on OpenSSL 3.0.

### M2 closeout, 2027-01-01

At release tag `v0.11.0` (`da5a714`), [run 53116656608](https://github.com/riipandi/kiseri/actions/runs/53116656608) passed the entrypoint version check on `linux/amd64` and `linux/arm64`, then promoted the manifest. The registry lists both platforms; `0.11.0`, `0.11` and `latest` resolve to the same digest. The earlier formula rehearsal passed on both macOS targets. Neither check depends on signed archive attestations, which remain separate work.
