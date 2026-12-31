---
status: partial
created: 2027-01-01T00:39:05+07:00
plan: plan-00025-maintainer-checks
---

# Handover: maintainer checks landed, the hosted image check is left

## What this session did

Plan-00025 ran on `feat/maintainer-audit` (draft PR <https://github.com/riipandi/kiseri/pull/113>, base `3cc5412`). Example changes run the Rust gate, a release installs its own formula and runs its own image before anything is public, a dropped select warns, and the audit has coverage, dependency, diagnostics and performance baselines. Evidence: the last section of `audit/audit-00002-maintainer-baseline.md`.

Ledger moves: issue-00017 resolved and archived, issue-00018 filed, four of the five items of issue-00016 resolved, issue-00009 notes the `libsql` 0.10.1 release.

## Commits

- `0e777a9` `docs: record Turso sync timing controls`
- `b57b5b8` `ci: check workspace example changes`
- `b056b8f` `ci(deps): cover video and sample dependencies`
- `8f2f6df` `docs: record direct dependency decisions`
- `fb0315e` `feat(core): warn on discarded SELECT queries`
- `8f648f2` `docs: classify Rust diagnostics and control evidence`
- `255e780` `docs: record database performance and resource baselines`
- `6eaeaca` `ci(release): verify the packaged CLI before promotion`
- `98f2014` `docs: align workspace and maintainer verification guidance`
- `a03b2cf` `docs: establish comparable Rust coverage baselines`
- `ab996a2` `test(core): exercise operation node traversal and transformation`

## What stayed open

- **M2, issue-00016.** `docker.yml` always pushes to GHCR, so the image check first runs hosted at the next release. Then set the item to resolved, phase 9 to done, and archive the plan.
- **issue-00018.** The owner approved the fix on 2026-12-31 as separate work: a wake flag in the Turso `block_on` of the tests and the worker, then the Turso suites and the repeated sync groups.
- **Owner decisions, no issue yet.** A local TLS fixture for `verify-ca` and `verify-full`, and attestations for the archives.
- **Next release is v0.11.0**, because the dropped-select warning breaks crates that deny warnings.

Next step: review and merge PR #113. Check the tree with `just verify`; rehearse the formula with `gh workflow run release.yml --ref <branch>`, which publishes nothing.

## The trap

- A harness that extracts a workflow step must fail when the step is empty. The macOS system Ruby could not read the YAML, and the empty script passed every case.
- `thread::park` has one token per thread. A `block_on` without its own flag loses wakes about once in 280 sync groups, which three trials cannot show.
- Keep the host idle during coverage runs. One Postgres case failed while an LLVM export ran beside it.
