---
status: done
created: 2026-12-21T04:17:52+07:00
plan: plan-00018-mysql-and-mariadb
---

# Handover: multi-table writes, explain, modify_end, and a private root CA, ready for v0.5.0

## Outcome

Plan-00018 phases 21 to 23 are done. PR #83 merged at `ae14b28` (phases 21 and 22 and the picks), and the close of the plan is this slice's docs commit. `main` still reports version 0.4.0: the version bump, the tag, and the publish are the release step (`ship`; `.agents/skills/ship/references/release.md`), and `## Unreleased` of `docsite/docs/0.x/en/releases.md` holds every v0.5.0 entry. The plan moved to `archive/`.

## What this session did

- **Phase 21** (`37164a5`, `feat(core): add multi-table writes, explain, and modify_end`): `update_table` and `delete_from` take an array or a `Vec` of tables (the new public trait `IntoWriteTables`); `UpdateQueryNode.table` became `tables`. `explain(format, options)` and `modify_end` on the select, insert, update, and delete builders, with `ExplainNode`, `ExplainFormat`, four explain hooks on `DefaultQueryCompiler`, and three new `Clause` variants (`MultiTableUpdate`, `MultiTableDelete`, `ExplainFormat`). K153 to K155. The conformance suite gained four cases, run on SQLite, Postgres, MySQL, and MariaDB (and Turso and libSQL for `explain`).
- **Phase 22** (`9b43347`, `feat(cli): verify TLS against a private root CA`): `sslrootcert=<path>` on `postgres://`, `mysql://`, and `mariadb://` URLs (`crates/kiseri-cli/src/root_cert.rs`), `sslmode=verify-ca` on Postgres (`ChainOnly` over `WebPkiServerVerifier` in `tls.rs`), and `MysqlDriverBuilder::root_certificate` and `kiseri_mysql::connect_with` for the MySQL side. K156 and K157. The new dependency is `rustls-pki-types` with `features = ["std"]`.
- **The picks** (`af420b5`): C6 to C9 in the plan's "CLI root CA picks" table, from the owner's review of phase 22.
- **Phase 23** (this commit, `docs: close the MySQL and MariaDB plan`): the **Breaking** entry for the node fields in the release notes, issue-00010 resolved and archived, issue-00011 opened for the MySQL `verify-ca` limit, K-rows and `index.md` current, this handover, the plan archived.

## Owner picks that changed the plan

- **`verify-ca` is Postgres-only (2026-12-21, C6).** `mysql_async` 0.37.1 tolerates a host-name mismatch only when the error text holds `NotValidForName`, and `rustls` 0.23 now writes `NotValidForNameContext` with other text, so `verify_identity=false` does nothing. `sslrootcert` on MySQL and MariaDB gives full verification. The v0.4.0 pages that said otherwise were corrected. The finding lives on as issue-00011.
- **`root_certificate` and `connect_with` stay public (C7, K157).** A URL has no root-certificate parameter in `mysql_async`, so the builder is the only way.
- **`sslrootcert` is refused with Postgres `disable`, `prefer`, and `require` (C8).** The file would be read and the chain still unchecked.
- **`rustls-pki-types` with `std` (C5, C9).** The approval named a `pem` feature that 1.16.0 does not have; its PEM reader is part of `std`.
- **Phase 21 design picks the owner reviewed:** `IntoWriteTables` takes names only (no subquery in the list); `explain` returns the builder and `execute` runs it, where Kysely's `explain` runs at once; `modify_end` text goes inside the parentheses of a subquery and in call order; SQLite's `explain` is bare (`explain query plan ..`) and refuses a format; per-server validity of a format or an option (`tree` on Postgres, `analyze` on MariaDB) stays a server error.

## Validation (the v0.5.0 rows)

| Check | Result |
| --- | --- |
| `just verify` (fmt, check, clippy `-D warnings`, nextest, doc, deny) | exit 0, rerun after the last code edit |
| `just test-sqlite`, `test-turso`, `test-libsql`, `test-pg`, `test-mysql`, `test-mariadb` | exit 0 each (conformance 119 cases on MySQL 8.4 and MariaDB 11.4, none skipped) |
| `cargo +1.90.0 check --workspace --all-features` | exit 0 |
| `cargo deny check` | advisories, bans, licenses, sources ok |
| Docsite | `rumdl check .` clean, `check-locales.mjs` "locales match", `just docsite-build` no dead-link report; every new snippet ran in a scratch crate with path dependencies, the TLS one against a live MySQL |
| CLI live run | throwaway Postgres 17 and MySQL 8.4 with a private CA under `/tmp`: `verify-full` and `verify-ca` connect with `sslrootcert` and fail without it or with another CA; `verify-full` fails on `127.0.0.1` (not in the certificate) while `verify-ca` connects; MySQL fails on the name with or without `verify_identity=false` |
| CI on PR #83 | every job green (MariaDB 10.11, 11.4, 11.8, MySQL 8.4 and 9.7, Postgres 17 to 19, Turso, libSQL) except `Public API changes`, which is `continue-on-error`: it reports the node fields (`UpdateQueryNode.table`, and the new fields), which the **Breaking** entry covers |
| Security review | one finding, fixed: the PEM parser's error can quote a line of the file, so the CLI reports only the path |

## State of the tree

`main` carries phases 21 and 22. The workspace version is 0.4.0. The MySQL driver page and the other install snippets still say 0.4, and the release commit moves every version string. The throwaway TLS containers and the CA files were removed; the `kiseri-*` development containers keep running.

## What stays open

- **The v0.5.0 release:** the bump to 0.5.0, `## Unreleased` becoming `## v0.5.0`, the tag, and the publish. `cargo semver-checks --workspace --release-type minor` should run after the bump and show only the listed node-field changes.
- **issue-00011:** MySQL and MariaDB `verify-ca`, until `mysql_async` matches the error variant or the owner picks a host-name override.
- **issue-00008** (the runner tests that fail once on a stale binary), **issue-00009** (the libSQL TLS connector waits for `hyper` 1), and **issue-00002** are unchanged.
- **Not built, on purpose:** `modify_front` on the query builders, `modify_end` and `explain` on `merge`, subqueries in the multi-table list, and MySQL's `update a join b on .. set` form.
