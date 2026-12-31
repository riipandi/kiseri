---
status: open
created: 2026-12-31T06:25:54+07:00
updated: 2027-01-01T00:33:56+07:00
summary: "Four of five items resolved by plan-00025. The packaged CLI checks landed and wait for the first hosted image build."
count: 5
---

# Maintainer baseline follow-up

Evidence and acceptance checks: [audit-00002](../audit/audit-00002-maintainer-baseline.md). Repair sequence: [plan-00025](../plans/plan-00025-maintainer-checks.md).

## M1. Select examples in Rust CI

- status: resolved (2026-12-31, plan-00025 phase 3: both selectors include `examples`, the gate runs `example-sqlite-basic`; pull request 113 ran the gate)
  area: CI

`Cargo.toml:3` includes examples but `.github/workflows/ci-rust.yml:17-28,74-77` omits them in both filters. A change only to an example can skip the gate. Match both filters and exercise an in-memory example.

## M2. Exercise the packaged CLI before promotion

- status: considering (trigger: the next release; the formula check passed on both macOS runners in manual run 52970231975 on 2026-12-31, and the image check passed locally on arm64. Resolve when `docker.yml` passes on both platforms)
  area: release

`.github/workflows/docker.yml:109-120,174-179` builds and inspects image metadata without invoking the entrypoint. `.github/workflows/release.yml:185` checks formula syntax, not installation. Test the actual packaged commands before promotion.

## M3. Account for independent video dependency roots

- status: resolved (2026-12-31, plan-00025 phase 4: `.github/dependabot.yml` names each of the four lock roots once; hosted update runs not observed)
  area: dependencies

`.github/dependabot.yml:8-9,34-35` only names the root Cargo workspace and docsite. The video npm lock and separate Cargo workspace (`docsite/video/samples/Cargo.toml:6`) need explicit update ownership.

## M4. Align the workspace map

- status: resolved (2026-12-31, plan-00025 phase 10: `shape.md` names both globs; metadata lists 12 crates and 16 examples)
  area: agent documentation

`.agents/docs/shape.md:11` omits `examples/*` from the membership expression even though line 26 calls the examples members. Match `Cargo.toml:3` and verify against metadata.

## M5. Diagnose a discarded SELECT builder

- status: resolved (2026-12-31, plan-00025 phase 6: `#[must_use]` on the type, consumer fixture and doctest controls pass)
  area: core

`crates/kiseri/src/query_builder/select_query_builder.rs:44-45,113` permits discarding a new query without an `unused_must_use` diagnostic. The external consumer probe in audit-00002 confirms it. The owner chose type-level `#[must_use]` for SELECT only on 2026-12-31.
