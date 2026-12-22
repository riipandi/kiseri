---
status: done
created: 2026-12-22T01:10:00+07:00
updated: 2026-12-22T13:30:00+07:00
plan: plan-00019-duckdb-driver
---

# Handover: the DuckDB driver, ready for v0.6.0

## Outcome

**Released (2026-12-22).** v0.6.0 shipped: PR #86 merged at `32a3bd1`, the release PR #87 (`chore(release): 0.6.0`) at `09336c2`, tag `v0.6.0`. The `Release` and `Release - Docker image` runs were green; nine crates are on crates.io at 0.6.0 (`kiseri-duckdb` new), the Homebrew tap is at `kiseri 0.6.0`, and `ghcr.io/riipandi/kiseri:0.6.0` has `linux/amd64` and `linux/arm64`. `Public API changes` reported no semver update required, so the notes have no **Breaking** entry. Plan-00019 is archived. The macOS linker warnings below are issue-00012. What follows is the state before the release.

Plan-00019 phases 1 to 9 are done on `feat/duckdb-driver` (draft PR #86). Phase 10, the final validation and the release, waits for the owner. `main` and the workspace still report version 0.5.0: the bump to 0.6.0, `## Unreleased` of `docsite/docs/0.x/en/releases.md` becoming `## v0.6.0`, the tag, and the publish belong to the release step (`ship`; `.agents/skills/ship/references/release.md`). The plan stays in `plans/` and moves to `archive/` after the release, as plan-00018 did.

## What this session did

- **Phase 2** (`cd69f7b`, `feat(core): add refusals and hooks for DuckDB`): seven `Clause` variants (`InsertOrAbortFailRollback`, `AutoIncrement`, `Identity`, `StoredGeneratedColumn`, `ForeignKeyAction`, `Savepoint`, `IsolationLevel`), the adapter flags `supports_savepoints` and `supports_isolation_levels` (default `true`, checked before any SQL), and the compiler hook `parenthesize_json_reference` (default `false`). K158 to K162. No other dialect's SQL changed.
- **Phase 3** (`1b547c0`): `kiseri-duckdb` with `DuckdbDialect`, `DuckdbQueryCompiler`, `DuckdbAdapter`, `DuckdbIntrospector` (K163, K164).
- **Phase 4** (`4492722`): `DuckdbDriver` and `DuckdbDriverBuilder` on `duckdb` `=1.20001.0`: one worker thread, the statement guard, the transaction abort, error kinds from messages, values, streaming, `interrupt` cancellation, one open per file (K165 to K170). The review picks U5 to U7 are in `496b8e3`.
- **Phase 5** (`cdc906b`): the conformance suite on DuckDB (`just test-duckdb`, 119 cases, no case skipped) and the `DuckDB integration` CI job.
- **Phase 6** (`7a64a30`): `duckdb:<path>`, `duckdb://<path>`, and `duckdb::memory:` in the CLI behind the opt-in `duckdb` feature (K171). The review picks U8 to U10 are in `280fc7f`.
- **Phase 7** (`502a4ee`, `chore(duckdb): package kiseri-duckdb for publishing`): `publish = false` removed, a README, `THIRD-PARTY-NOTICES`, the `deny.toml` comment naming `arrow`, and a CI step that checks the crate without default features on Rust 1.90.
- **Phase 8** (`bbff31a`, `docs: document DuckDB`): the DuckDB page in both languages, every page that lists databases or drivers, the CLI pages, the custom dialect page, the READMEs, `PRODUCT.md`, the homepage text, and the `## Unreleased` entries.
- **Phase 9** (this commit, `docs: record the DuckDB release in the ledger`): D77 lists U5 to U10 and the corrected extension note, K171 names the spill folder, `rust.md`, roadmap-00002 DR-2 landed, `index.md`, this handover, and the plan's statuses.

## Owner picks that changed the plan

U1 to U4 and P1 to P14 are the plan's picks, recorded as D77. The review picks, each from the owner's reading of a phase:

- **U5:** the savepoint and isolation refusals say "this database"; `DialectAdapter` has no public name method.
- **U6:** the builder keeps `read_only`, `threads`, `max_memory`, and `acquire_timeout`.
- **U7:** the conformance profile reads JSON and UUID columns as text.
- **U8:** a failed statement does not end the transaction in the driver: `rollback` works and `commit` returns `TransactionAborted`.
- **U9:** `migration:fresh` drops views, tables in passes, then sequences.
- **U10:** `database:drop` leaves the `<file>.tmp` spill folder, and the docs say so.

## Validation

| Check | Result |
| --- | --- |
| `just verify` after phases 7 and 9 | exit 0 (fmt, check, clippy `-D warnings`, nextest, doc, deny) |
| `cargo publish --workspace --dry-run --locked` | nine crates package, `kiseri-duckdb` includes `THIRD-PARTY-NOTICES` and both licenses |
| `cargo deny check` | advisories, bans, licenses, sources ok |
| `cargo +1.90.0 check -p kiseri-duckdb` | ok with `--all-features` and with `--no-default-features` |
| `just test-duckdb` | 119 conformance cases and the DuckDB-only suites pass |
| Docsite | `rumdl check .` clean, `check-locales.mjs` "locales match", `just docsite-build` with no dead-link report; every Rust snippet of the DuckDB page ran in a scratch test against DuckDB 2.0.1 and printed the text the page shows |
| CLI live run | phase 6, against a scratch file under `/tmp` |
| CI on PR #86 | `Public API changes` was still running when phase 8 landed; the diff adds no `pub` item that breaks existing code (`Clause` is `#[non_exhaustive]`, the new trait methods have defaults), so `## Unreleased` has no **Breaking** entry |

## State of the tree

The tree carries every phase but the release. `cargo semver-checks` is not installed locally, so the CI job decides the **Breaking** question; read its output on PR #86 before the release. A cold build of `libduckdb-sys` takes about 3 minutes and fills about 18 GB of `target/debug/build`: prune it (`cd target/debug/build/libduckdb-sys; /bin/ls -t | tail -n +5 | xargs rm -rf`) when the disk runs low. `just verify` prints linker warnings about `libduckdb_static_extension_autoregister.a` on macOS; they come from `libduckdb-sys` and the build exits 0.

## What stays open

- **The v0.6.0 release (phase 10):** the full test matrix of the plan, the version bump, `## Unreleased` becoming `## v0.6.0` with its summary and highlights, the tag, and the publish; then archive plan-00019 and this handover's plan row.
- **Third-party notices:** `libduckdb-sys`'s source archive holds no license files, so the texts in `THIRD-PARTY-NOTICES` come from `third_party/*/LICENSE` of the upstream tag `v2.0.1`. A `duckdb` upgrade needs the file regenerated.
- **DuckDB upgrades:** the abort and the error strings are 2.0.1's; the pinned tests fail first, then the K-rows change.
- **Not built, on purpose:** a pool of connections, a sequence builder, ICU (`bundled-icu`), the other `duckdb` features (`vtab-*`, `appender-*`), and extension loading.
