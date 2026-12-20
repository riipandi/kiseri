---
status: done
created: 2026-12-20T18:17:25+07:00
plan: plan-00018-mysql-and-mariadb
---

# Handover: the stream decode fix is ready for v0.3.1; MariaDB is next

## What this session did

Closed plan-00018 phase 15 on `fix/stream-decode-error-frees-connection` (draft PR #74), then shipped the fix as v0.3.1, the patch release that R2 names. Phase 14 (`4f68c2b`) had already landed the fix: after a `stream_as` decode error, `RowStream` drains and discards the remaining chunks, so the connection is released and the stream yields `None`, as a database error does. No public item and no SQL change. The rustdoc, `streams.md` and `dropped.md` in both languages, and the `## Unreleased` Streams entry landed with it.

This commit records the ledger: plan-00018 phase 15 `done` (the plan stays `in-progress`), roadmap-00003 RI-11 `landed` (ships with v0.3.1), and `index.md`.

## Commits (this slice)

- `4f68c2b` (phase 14) `fix(core): free the connection after a stream decode error`: the fix, two core tests, two conformance cases on every driver, the docs in both languages, the Streams entry.
- This commit (phase 15) `docs: record the stream decode fix`: the plan's phase 15, roadmap-00003 RI-11, this handover, `index.md`.

## State of the tree

- `main` carries v0.3.0 (`dbb9fea`, PR #73 merged). The release of v0.3.1 starts from `release/v0.3.1` after PR #74 merges: the workspace version and the `kiseri*` path dependencies move to `0.3.1`, `## v0.3.1` takes the Streams entry, and `## Unreleased` is left empty.
- The semver check of v0.3.1 must report no breaking change: the release only fixes behavior.
- MySQL 8.4 (`127.0.0.1:3306`) and MariaDB 11.4 (`127.0.0.1:3307`) were started with `just compose-up` and are left running. The Postgres and libSQL containers were already up and are untouched.

## What stays open

- **v0.3.1 release.** Its steps are in `.agents/skills/ship/references/release.md`. If `HOMEBREW_TAP_TOKEN` or `CARGO_REGISTRY_TOKEN` is not set, the release run fails before it builds anything, and the owner sets the secret. This handover is `partial` until the GitHub Release is rewritten and checked.
- **Phase 16, MariaDB (v0.4.0).** `MariadbDialect` and flavor detection, on branch `feat/mariadb-dialect`. Per R5 it starts from `main` after v0.3.1 merges, and it needs the owner's go-ahead as every phase does. Its Lands and Validation are in plan-00018 phase 16.
- **issue-00008 (runner test flake)** is still open.

## Traps

- **`just test-mysql` stops with "set MYSQL_URL"** when the variable is not exported. `just` reads `.env` only when it exists, and an agent must not read or source it: export the compose URLs on the command line, with `MARIADB_URL` for the refusal test.
- **A MySQL migration is not atomic.** A failed one leaves its earlier statements and no migration row; the docsite (`migrations/index.md`, "Databases that cannot roll back DDL") has the recovery steps.
- **A stream's connection is released only when it ends.** After a decode error the stream drains the rest of the result, so a slow result means the drain takes as long as the query; a dropped stream still cancels the query.

## Where the open threads went

The releases this handover waited for shipped (v0.3.0 and v0.3.1). Phase 16 onward is in handover-00018; the runner test flake stays in issue-00008.
