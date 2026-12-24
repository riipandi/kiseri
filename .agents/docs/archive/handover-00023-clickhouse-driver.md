---
status: done
created: 2026-12-24T22:22:26+07:00
plan: plan-00022-clickhouse-driver
---

# Handover: the ClickHouse driver, ready for v0.9.0

## Outcome

Plan-00022 phases 1 to 9 are done on `feat/clickhouse-driver` (PR #100). Phase 10, the final validation and the release, follows. The workspace still says 0.8.0: the version bump, `## Unreleased` of `docsite/docs/0.x/en/releases.md` becoming `## v0.9.0`, the "v0.8.0 is the latest" lines of the docsite, the tag, and the publish belong to the release step (`ship`).

## What landed

- **Phase 1** (`eaff08f`): D80 and the `clickhouse` service in `compose.yaml`.
- **Phase 2** (`611ffc4`): the compiler hooks and `Clause` variants. K198 to K203.
- **Phase 3** (`74fd82d`): `ClickhouseDialect`, its compiler, adapter, and introspector. K204 to K206.
- **Phase 4** (`ef1a4c0`): `ClickhouseDriver`. K207 to K212.
- **Phase 5** (`a69f5e1`, `597f3d9`, `96dc8b6`, `2eab353`): `Vec<u8>` reads text on every driver, typed writes on 26.3, the conformance suite, and CI on 26.3 and 26.8. K213 to K216.
- **Phase 6** (`ad1de16`, `306b86a`): seeds without a transaction, and the CLI. K217, K218.
- **Phase 7** (`1684415`): the crate's README and licenses, the MSRV step, and `clickhouse` as a default feature of `kiseri-cli` (P14).
- **Phase 8** (`7f24751`): the ClickHouse page and the pages that list databases, in both languages.
- **Phase 9** (this commit): DR-3 landed, the ledger, and this handover.

## Traps

- **A plain insert must go through `input(..)`.** `JSONCompactEachRow` straight into a table stores a null as `0` in a number column, with no error.
- **26.3 is stricter than 26.8:** no `"t"."id"` in `alter table .. update` or `delete` (K213), no SQL after the `values` of an insert, and no `not null` in an `alter table`.
- **A killed migration leaves `kiseri_migration_lock`.** The next run waits 60 s, then names the table to drop. There is no unlock command.
- **An alias hides a column of the same name** (K215). Kiseri leaves it as ClickHouse reads it.

## Validation

| Check | Result |
| --- | --- |
| `just test-clickhouse` on 26.3 and 26.8, the eight other suites | passed at `306b86a`; phases 7 to 9 change no Rust code but a comment and a default feature |
| Release builds | the four targets build with `turso`, `libsql`, and `clickhouse` |
| Packaging | eleven crates package in a dry run without the verify build; the verify build needs the new version and runs in the release step |
| MSRV, `cargo deny` | pass |
| Docsite | the site build and `check-locales.mjs` pass; the page's snippets ran on both versions |
| Security review | phases 4 and 6, no vulnerability |

Not tested: `clickhouses://` against a real TLS server, ClickHouse Cloud, clusters, and replicated tables.

## What stays open

- **Phase 10,** with the matrix of the plan, then plan-00022 to `archive/`.
- **`schema:generate`** writes every ClickHouse column as `kiseri::Value`, as on MySQL, DuckDB, and SQL Server.
- **issue-00014,** one item about poolers, is unrelated and still open.
