---
status: done
created: 2026-12-20T16:55:00+07:00
plan: plan-00018-mysql-and-mariadb
---

# Handover: MySQL is built, packaged, and documented for v0.3.0; final validation, the merge, and the release are open

## What this session did

Executed plan-00018 phases 3 to 12 on `feat/mysql-and-mariadb-driver` (draft PR #71; phases 1 and 2 were earlier on the same branch). `kiseri-mysql` has the MySQL dialect and a driver on `mysql_async` 0.37.1 and `deadpool`'s core, tokio only, with an optional `tls` feature (rustls on `ring`, TLS 1.2 and 1.3, `webpki-roots`). The compiler refuses what MySQL cannot run (`Clause` has 37 variants now: 15 added for MySQL's gaps and 7 for its write-path builders), the builders gained the MySQL write forms, the migrator builds its statements from nodes, and the migration lock is a polled `get_lock`. The `kiseri` command reaches MySQL, over TLS too. The crate is publishable (`cargo publish --workspace --dry-run --locked` packages eight crates). The docsite, READMEs, and release notes (`## Unreleased`) say so in both languages, and the Indonesian text of the whole release was reviewed. The decisions are D76 (M1 to M16, R1 to R5, with P1, P3, and P4 still ahead) and the differences are K122 to K143.

Ledger moves in this slice: plan-00018 phases 1 to 12 `done`, 13 to 22 `pending`; roadmap-00002 DR-5 `landed`; roadmap-00003 RI-12 and RI-13 `landed` (RI-9 and RI-11 stay `taken`); `handover-00015` marked `done` and moved to `archive/` (the release it waited for shipped); `index.md` current.

## Commits (this slice)

- `b10af90` (phase 1) research notes and D76, with `6656b15`, `563b686`, `f7449a0` (the plan and its picks) and `d259cb3` (MySQL and MariaDB in `compose.yaml`).
- `6c00624` (phase 2) actions pinned by SHA, tokens moved to their steps, the `Public API changes` job (RI-12, RI-13).
- `c40e4f6` (phase 3) the migrator's statements from nodes (K122). `65bf07d` and `f3b739c` (phase 4) the compiler hooks, the seven refusing clauses, and the MySQL test compiler (K123 to K125). `d6430ec` (phase 5) `ignore`, `on_duplicate_key_update`, update and delete `order_by` and `limit`, `modify_column`, `add_index`, `unsigned` (K126 to K131).
- `5edd4e8` (phase 6) `MysqlDialect`, the adapter, and the introspector (K132, K133). `bbd4fc5` (phase 7) the driver, `3545308` TLS 1.2 (K134 to K140).
- `94e9329` (phase 8) the conformance suite on MySQL 8.4 and 9.7. `24d7c90` (phase 9) the CLI on MySQL (K141 to K143), `54b9026` the justfile split into `scripts/` modules, `3d9a215` more runs of the runner-test flake in issue-00008.
- `83e4e6c` (phase 10) packaging, the crate README, the MSRV step for `kiseri-mysql` without `tls`, and the CLI's TLS. `fbd8e1f` (phase 11) the docsite and READMEs. The commit after it (phase 12) is this ledger.

## Owner picks that changed the plan

- **The CLI reaches MySQL over TLS (2026-12-20, phase 10).** `kiseri-cli`'s `mysql` feature turns on `kiseri-mysql/tls`: no new crate (M4's stack). `require_ssl=true` checks the chain against `webpki-roots` and the host name, `verify_identity=false` skips the name, `verify_ca=false` accepts any certificate, and a private root has no URL form (K141, M13 amended).
- **A `cast` is not mapped (2026-12-20).** Kysely passes the type through, so a `cast` to `integer`, `bigint`, `varchar(n)`, `numeric`, `boolean`, or `timestamp` is a server error on MySQL; only `text` is written as `char`. The docsite lists what MySQL takes (K122).
- **A MariaDB server and a `mariadb://` URL are refused with a message that names v0.4.0** (R3, K136, K141), so there is no half-working mode.

## Validation

| Check | Result |
| --- | --- |
| `just verify` | exit 0 at phases 10 and 11 |
| `just test-mysql` (phase 10, `MYSQL_URL` and `MARIADB_URL` set to the compose servers) | green: 49 unit, 10 compile, 113 conformance cases (none skipped), 18 driver, and 4 CLI tests, the TLS one included |
| `cargo hack check -p kiseri-mysql -p kiseri-cli --each-feature --locked` | 16 of 16 feature sets for `kiseri-mysql` |
| `cargo +1.90.0 check -p kiseri-mysql` | clean with all features, the defaults, and `--no-default-features` |
| `cargo publish --workspace --dry-run --locked --allow-dirty` | eight crates, in the order `kiseri-macros`, `kiseri`, `kiseri-mysql`, `kiseri-postgres`, `kiseri-sqlite`, `kiseri-libsql`, `kiseri-turso`, `kiseri-cli` |
| `cargo deny check`, `cargo tree -i aws-lc-rs`, `cargo tree -i openssl` | clean; no match for either crate in the CLI's tree |
| CLI TLS against the compose MySQL 8.4 (self-signed certificate) | `require_ssl=true` fails with `UnknownIssuer`; `verify_ca=false` connects over TLS 1.3 on `127.0.0.1` and `localhost`; `database:create`, `sql`, and `database:drop` work over TLS |
| Docs | `just docsite-build`, `node docsite/scripts/check-locales.mjs`, `rumdl check .`; every link anchor the release added resolves; every Rust snippet of the MySQL page ran against the compose MySQL from a scratch crate |

## What stayed open / the traps

- **Phase 13 (final validation and the release of v0.3.0)** is the owner's: the test matrix, `rust-verify-harden`, `security-review` over `origin/main..HEAD`, the merge of PR #71, and the `ship` release. Before the tag: the docs still say the latest release is v0.2.0 and show `"0.2"` in install snippets, and the new pages say "ships in v0.3.0"; the release notes' `## Unreleased` becomes `## v0.3.0` with its date. The `Public API changes` job reports node struct fields and the `ModifyColumn` variant: the notes carry them as `Breaking:`.
- **Later phases (14 to 22)** stay pending: v0.3.1 (RI-11), v0.4.0 (MariaDB, `MariadbDialect`, flavor detection, RI-9), v0.5.0 (multi-table writes, `explain`, `modify_end`).
- **Never exercised:** TLS against a server with a certificate from a public authority (only the self-signed compose server and a `verify_ca=false` link ran), MySQL below 8.4, and a `LockTimeout` after an hour.
- **Trap: `just test-mysql` stops with "set MYSQL_URL"** when the variable is not exported; `just` loads `.env` only when it exists, and an agent must not read or source it, so export the compose values (`mysql://root:kiseri@127.0.0.1:3306/kiseri_test`, and `MARIADB_URL` for the refusal test) on the command line.
- **Trap: a MySQL migration is not atomic.** A failed one leaves its earlier statements and no row; the next run fails on the first statement that already ran. The recovery steps are in the docsite (`migrations/index.md`, "Databases that cannot roll back DDL").
- **Trap: the anchor of the isolation level heading changed** to `isolation-level-and-access-mode-postgres-and-mysql` in both languages; a link to the old one resolves to the page top without a build error, because Rspress does not check anchors.
- **Trap: `mysql_async` cannot take a private root from the URL.** A CLI user with a private authority has only `verify_ca=false`; a proper fix is a library option or a config key, and needs a decision.
- **Trap: `pkill -f <text>` kills the shell that holds the text in its own command line.** Use a pid.
- **issue-00008 (runner test flake)** is still open; `3d9a215` recorded more runs.

## Where the open threads went

The releases this handover waited for shipped (v0.3.0 and v0.3.1). Phase 16 onward is in handover-00018; the runner test flake stays in issue-00008.
