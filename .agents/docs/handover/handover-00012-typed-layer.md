---
status: done
created: 2026-12-16T21:55:01+07:00
plan: plan-00014-typed-layer
---

# Handover: the typed layer landed on one branch, merged with the CLI flag work

## What this session did

Finished plan-00014 (roadmap Phase 5) on `feat/typed-layer` (PR #50). Phases 1 to 5 were done in earlier sessions: typed column handles and a typed `and_where` (K105 to K108), `#[derive(Table)]` (T9 to T11), typed inserts and updates (K109, T12 to T14), `kiseri schema:generate` (K111), and the Typed queries guide with `examples/sqlite-typed-queries`. This session merged PR #52 (`-D, --dir` and `--env-file`) into main, then merged main (with #51, the eight-digit migration prefix, and #52) into the typed-layer branch, and adapted the branch: the `schema:generate` docs name `-D, --dir`, a test runs it from another directory with `--dir` and `--env-file`, and a test fixture uses the eight-digit prefix. Phase 6 wrote D72 in full (T1 to T15, P1 to P6), updated D3, D12, and K1, corrected the conformance counts in `shape.md` (107 cases, 110 with the value features, 220 Postgres tests), and added the golden-file rule to `rust.md` and a typed-layer line to `crates/AGENTS.md`.

Owner picks of 2026-12-16 recorded: T15 (the generated schema file stays plain; the docs tell users to put `#[allow(dead_code, unreachable_pub)]` on `mod schema;`), and the Kiseri column dates of the Diesel and SQLx comparison pages went back to 2026-12-13 (only the typed-layer cell was checked).

K-row renumbering: PR #52 took K110 for the CLI flags while the typed-layer branch held K105 to K110, so the typed layer's generator row became K111 (every reference was in `architecture.md` and the plan note). The agent docs now say K1 to K111 and D1 to D72.

Ledger moves: plan-00014 and handover-00011 moved to `archive/`; roadmap Phase 5 is landed.

## Commits (this slice)

- `chore: merge main into feat/typed-layer` — the merge, with K111 and the release-note count (139).
- `fix(cli): schema:generate follows --dir and the eight-digit prefix` — the adaptation, T15, the comparison dates.
- `docs: record the typed layer and close plan-00014` — Phase 6.

## Final validation (phase 7)

On the merged tree (`origin/main` with #51 and #52 plus the typed layer): `just verify` green (1133 nextest tests, doc tests, `cargo deny`), `just test-sqlite` (171 passed), `just test-pg` (554 passed, all features, both runtimes), `just hack` (6892 passed over 529 test binaries), `just docsite-build`, and `rumdl check .` (177 files). `rust-verify-harden` over `origin/main..HEAD`: no `unsafe`, no `unwrap` or `expect` outside tests, no raw SQL helper in the new code, no crate-boundary change, no new dependency (the lock gains the example crate only). `security-review`: no finding; names from a database reach the generated file only as an ASCII identifier, a `{:?}` literal, or a comment with control and bidirectional characters replaced, and a macro doc string goes through `#[doc = ...]` as a literal. One low note, not changed: `schema:generate` rewrites a marked file through a symlink at the output path, which is the user's own path.

## What stayed open / the trap

- **Merging PR #50 waits for green CI on Postgres 17, 18, and 19**; the first release is v0.1.0 and no tag is cut by this work.
- **Trap: counts in `releases.md`.** The "All changes (N)" number must equal the bullets inside the `<details>`; two branches that each add an entry conflict on it, and the merged number is neither side's (count with `awk '/<details>/{f=1} /<\/details>/{f=0} f&&/^- /{n++} END{print n}'`).
- **Trap: K-row IDs collide across parallel branches.** Whichever branch lands second renumbers its rows and greps the tree for the old ID.
