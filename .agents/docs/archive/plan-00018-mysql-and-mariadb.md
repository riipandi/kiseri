---
status: done
created: 2026-12-20T10:46:00+07:00
updated: 2026-12-21T04:17:30+07:00
releases:
    - version: v0.3.0
      scope: MySQL, the write-path builders, RI-12, RI-13
      phases: 1-13
    - version: v0.3.1
      scope: RI-11
      phases: 14-15
    - version: v0.4.0
      scope: MariaDB, RI-9
      phases: 16-20
    - version: v0.5.0
      scope: multi-table writes, explain, modify_end, a private root CA in the CLI
      phases: 21-23
phases:
    - id: 1
      title: Research, decision records, and the new release targets
      status: done
      note: "2026-12-20: D76 records M1 to M16, P1 to P4, and R1 to R5, with every claim cited to the two research notes. roadmap-00002 and roadmap-00003 updated; docsite roadmap, drivers index, planned pages, FAQ, and PRODUCT.md moved to the new targets in both languages. P1 as written says mysql_async marks MariaDB in the handshake; the notes say the flag is private, so D76 has the driver read select version() and Phase 16 settles it."
    - id: 2
      title: Release workflow hardening and semver checks (RI-12, RI-13)
      status: done
      note: "2026-12-20: 17 actions pinned by SHA with their tags in 44 uses, in the workflows and the setup action; the tap and crates.io tokens moved to their steps; a non-blocking Public API changes job (cargo-semver-checks 0.52.0 ran clean against 0.2.0 locally); the formula placeholder check made to fail the step. actionlint clean, act dry run of release.yml, the render step run locally."
    - id: 3
      title: Migrator statements built from nodes
      status: done
      note: "2026-12-20: the read of applied rows, the insert, and the delete are nodes compiled without plugins. Two public hooks: DefaultQueryCompiler::get_cast_data_type (the cast type, text by default, char for MySQL) and DialectAdapter::current_schema_query (a statement, not a function name: the alias is `schema`, which MySQL reserves, and a node would quote it and change the Postgres text). tests/migrator_sql.rs pins the SQLite and Postgres statements, captured before the change and unchanged after it. K122."
    - id: 4
      title: Compiler hooks and refusals for MySQL
      status: done
      note: "2026-12-20: seven Clause variants (the three returning kinds, on conflict, full join, filter where, materialized cte), refused before the clause is written. Hooks visit_default_values and index_using_before_on; the JSON path escape hook and the string escape already existed. tests/common has MysqlTestCompiler, and test_sql now checks MySQL for every existing case, derived from the SQLite text with backticks, with explicit arms where it differs; tests/mysql_compiler.rs ports Kysely's MySQL cases and the injection strings. SQLite and Postgres expectations are unchanged. The explain hook waits for Phase 21, which adds the node. Gaps left as server errors (update from, deferrable, if not exists on create index, partial index, with before insert) are in K123. K123 to K125. security-review: no findings."
    - id: 5
      title: MySQL write-path builders
      status: done
      note: "2026-12-20: insert ignore, on_duplicate_key_update(_expr), update and delete order_by and limit, modify_column(_with), add_index, and unsigned, each with its node, a Clause (InsertIgnore, OnDuplicateKeyUpdate, UpdateOrderByLimit, DeleteOrderByLimit, ModifyColumn, AddIndex, Unsigned), and a K-row (K126 to K131); K34 rewritten. SQLite and Postgres refuse all seven; the bundled SQLite rejects update and delete limit, checked in kiseri-sqlite. Kysely's cases ported in insert, update, delete, and schema tests. Picks to confirm: on_duplicate_key_update takes one assignment per call (K127); ignore is separate from or_ignore (K126)."
    - id: 6
      title: The kiseri-mysql crate and MysqlDialect
      status: done
      note: "2026-12-20: crates/kiseri-mysql (publish = false, in the workspace) with MysqlDialect, MysqlQueryCompiler, MysqlAdapter (no transactional DDL; get_lock(name, 0) polled, K132), and MysqlIntrospector (lower-case aliases, MariaDB's text NULL default, K133); all three hold a crate-private Flavor, built as MariaDB only by unit tests, so v0.4.0 adds MariadbDialect with no public change. The driver feature exists and is empty until Phase 7. Eight more refusing Clause variants (UpdateFrom, Deferrable, CreateIndexIfNotExists, DropIndexIfExists, PartialIndex, WithBeforeInsert, KeyRowLock, OffsetWithoutLimit), each checked against MySQL 8.4.13 (all error 1064) and with a snapshot test; SQLite and Postgres output unchanged; K123 rewritten. Open: MySQL cast takes only char, signed, unsigned, decimal, double, float, real, binary, date, datetime, time, json, so cast to integer, varchar, numeric, boolean, or timestamp fails at the server (K122 says so; a mapping needs an owner pick)."
    - id: 7
      title: The MySQL driver
      status: done
      note: "2026-12-20: MysqlDriver, MysqlDriverBuilder (max_size, wait_timeout, statement_cache_size), and MysqlError in crates/kiseri-mysql on mysql_async 0.37.1 (minimal-rust) and deadpool's core. Each statement runs on a task that owns the pooled connection; a dropped future gets KILL QUERY from a second connection, a reset, and a return to the pool (KillSession closes it, IgnoreQuery waits). Session setup (utf8mb4, time_zone +00:00, sql_mode without NO_BACKSLASH_ESCAPES, CLIENT_FOUND_ROWS, prefer_socket off) runs on connect and after every reset. Transaction control and savepoints go as text; release savepoint is rewritten to the long form MySQL needs. A MariaDB server and a mariadb:// URL are refused with a message that names v0.4.0. tls feature (rustls + ring, TLS 1.3 only, deny.toml allows CDLA-Permissive-2.0). K134 to K140. tests/driver.rs ran 17 cases against MySQL 8.4.13 and the refusal against MariaDB 11.4. Open: connect_timeout and the idle check are fixed, not builder options; tls12 is off."
    - id: 8
      title: Conformance and CI on MySQL
      status: done
      note: "2026-12-20: tests/conformance.rs in kiseri-mysql runs all 113 cases on MySQL 8.4 and 9.7, none skipped (a database per case, seed::MYSQL with varchar keys, `just test-mysql`, a CI matrix of 8.4 and 9.7 with a MariaDB service for the refusal test). Profile gained 20 fields (returning per statement kind, on_conflict, update_from, with_before_insert, materialized_ctes, aggregate_filter, index_if_exists, partial_indexes, drop_index_on_table, inline_references, transactional_ddl, first_insert_id, text_type, cast_integer, cast_float, uuid_as_text, view_columns_keep_shape, not_null_names_table), and the cases assert the compiler's refusal where a dialect cannot run a clause. No functional_indexes field: functional indexes run on MySQL 8.4 and 9.7 as the case writes them. The suite found a driver bug, fixed here: a connection whose stream was dropped or ended on an error answered the next statement with connection_gone; it now waits for the stream's task. Loosened: a syntax error message check (`syntax`), and the begin of an unsupported isolation level may fail as a driver error. TLS 1.2 landed in its own commit before this one."
    - id: 9
      title: The CLI on MySQL
      status: done
      note: "2026-12-20: the mysql feature is on by default in kiseri-cli, mysql:// opens MysqlDriver as Engine::Mysql, and mariadb:// is refused at parse with a message that names v0.4.0 and never echoes the URL. MysqlAddress reads the host and the database for the guard as the url crate does; database:create, drop, and reset run through a maintenance URL, the server's own databases are refused for drop, and migration:fresh drops views and tables in one statement each so the server orders the foreign keys. schema:generate writes every MySQL column as kiseri::Value (no mapping yet). tests/mysql.rs (ignored, module against_mysql, which just test-pg skips) and the CI mysql job run the CLI against scratch databases. K141 to K143. A live run of database:create, migration:run, status, rollback, seed:run, sql, migration:fresh, database:reset, and database:drop on MySQL 8.4 passed, and security-review found one issue, fixed here: a URL that asked for TLS (require_ssl=true) in a build without the tls feature made mysql_async panic, and now fails with a message (kiseri-mysql, so the CLI too). The CLI is built without TLS for MySQL."

    - id: 10
      title: Packaging kiseri-mysql
      status: done
      note: "2026-12-20: publish = true, the two license files, docs.rs metadata, and a README in the style of the dual-license rewrite; the MSRV job also checks kiseri-mysql without tls and as the dialect alone (1.90.0 clean on all three feature sets); cargo publish --workspace --dry-run --locked packages eight crates (kiseri-macros, kiseri, kiseri-mysql, kiseri-postgres, kiseri-sqlite, kiseri-libsql, kiseri-turso, kiseri-cli); cargo deny check clean (CDLA-Permissive-2.0 already allowed). The release archives and the GHCR image build kiseri-cli with its defaults plus turso and libsql, so they include MySQL. Owner decision, 2026-12-20: kiseri-cli's mysql feature turns on kiseri-mysql/tls, so a remote mysql:// URL that asks for TLS works from the CLI (K141); require_ssl=true checks the chain against webpki-roots and the host name, verify_ca=false encrypts without authenticating, and a live run against the compose MySQL 8.4 (self-signed certificate) confirmed UnknownIssuer without verify_ca=false and TLS 1.3 with it. A CLI test covers both."
    - id: 11
      title: Docsite and READMEs for MySQL
      status: done
      note: "2026-12-20: the MySQL page is a shipped page (Ships in v0.3.0 banner) with connect, pool, TLS, session, values, errors, transactions, cancellation, migrations, and limits; every snippet ran against the compose MySQL 8.4 from a scratch crate, and the compile-only ones were captured with their output. Updated in both languages: installation, drivers index, official drivers, MariaDB, migrations (non-transactional DDL and a recovery procedure), writes, tables, indexes, introspection, transactions, errors, cancellation, execute, limitations (a MySQL driver section: casts are passed through, refused clauses), roadmap, FAQ, introduction, comparison, the CLI pages (mysql://, the mariadb:// refusal naming v0.4.0, MySQL over TLS), and the homepage text; release notes under Unreleased (en only, as for every release); README.md and PRODUCT.md. The Indonesian text of the whole release (phase 1 included) was reviewed: a stray word at the end of a roadmap item removed, three phase 1 sentences made plainer, and the new pages written in kamu form with English technical terms and explicit English anchors. The anchor of the isolation level heading became isolation-level-and-access-mode-postgres-and-mysql in both languages."
    - id: 12
      title: Agent docs sync and handover for v0.3.0
      status: done
      note: "2026-12-20: K122 (the cast names MySQL takes, passed through not mapped), D1 (the eighth crate), and D76 (M13 amended for the CLI's TLS, the cancel note, a Landed paragraph) are current, and K1 to K143 are all in architecture.md (the only K-row cited in code, K141, exists). shape.md (docs.rs list), crates/AGENTS.md (the mysql_async driver), index.md (K range, plan and roadmap rows), roadmap-00002 DR-5 landed, roadmap-00003 RI-12 and RI-13 landed (RI-9 notes the MySQL CLI TLS); handover-00016 written and handover-00015 archived as done. The plan stays in-progress: phase 13 and phases 14 to 22 are the owner's."
    - id: 13
      title: Final validation and release of v0.3.0
      status: done
      note: test matrix green on b4912ff's tree (cargo audit flags RUSTSEC-2026-0258, ignored in deny.toml since v0.2.0); released as v0.3.0 from release/v0.3.0
    - id: 14
      title: Release the connection after a stream_as decode error (RI-11)
      status: done
      note: "2026-12-20: after a decode error `RowStream` marks itself draining, and its next poll reads and discards the remaining chunks (an error among them is dropped) until the body finishes, so the lease is released and the stream yields None, as a database error does since 514aaae. No public item, no SQL change. Two core tests (the connection is released and the transaction commits) and two conformance cases on every driver. Ran: just verify, test-sqlite, test-turso, test-libsql, test-pg, test-mysql (MariaDB container up for the refusal test). Rustdoc of stream, the transaction doc, streams.md and dropped.md in both languages, and the release notes updated."
    - id: 15
      title: Docs, validation, and release of v0.3.1
      status: done
      note: "2026-12-20: the stream docs (rustdoc of stream, the transaction doc, streams.md and dropped.md in both languages) and the Unreleased entry landed with phase 14 in 4f68c2b; this commit records RI-11 as landed in roadmap-00003 and handover-00017. Docs gates green. The v0.3.1 release (release/v0.3.1, the tag, the release workflow) follows under the owner's ship request."
    - id: 16
      title: MariadbDialect and flavor detection
      status: done
      note: "2026-12-20: MariadbDialect, AnyMysqlDialect (non_exhaustive, with cancel_strategy), and kiseri_mysql::connect(url).await, the only new public items. The compiler, adapter, and introspector of v0.3.0 already held the flavor, so the dialects share a crate-private Parts. MariaDB accepts returning on insert and delete and `if exists` on an index, and refuses update returning, lateral, and the JSON path (existing Clause variants). The driver no longer refuses MariaDB and reads a mariadb:// URL as mysql://; the pool reads select version() on each new connection, and a dialect picked for the other flavor logs one tracing warning (tracing, already a workspace dependency, joins the driver feature). Error 4025 is a CheckViolation. K144 to K148, with K123, K133, K136, and K139 amended. `for share` and the `->` operator chain are refused through the new Clause::ForShare and Clause::JsonOperatorChain (owner-approved, K149, K150); `for update of` and `delete .. as` stay server errors on MariaDB (K146). Ran: just verify, the 6 MariaDB 11.4 tests of tests/mariadb.rs, and the MySQL suites; the docsite pages stay as released until phase 20, and releases.md has no id twin."
    - id: 17
      title: Conformance and CI on MariaDB
      status: done
      note: "2026-12-21: tests/conformance_mariadb.rs runs all 115 cases on MariaDB 10.11.x, 11.4.14, and 11.8.10, none skipped (`MariadbDialect`, database per case, shared setup in tests/common). Profile gained three fields: unique_names_table (MariaDB's duplicate message names the index only), functional_indexes (MariaDB has none, so the case asserts the server rejects the index), and json_as_text (its json is longtext). The MariaDB profile sets returning on insert and delete, index_if_exists, and inline_references; endless_number reads rows from the sequence engine, because a sleeping statement ended late after KILL QUERY on MariaDB and two parallel cancellation cases failed most runs. `just test-mariadb`, `just test-mysql` skips the module against_mariadb and needs no MARIADB_URL, and CI has a MariaDB matrix of 10.11, 11.4, and 11.8 (the MySQL job lost its MariaDB service)."
    - id: 18
      title: The CLI on MariaDB
      status: done
      note: "2026-12-21: mariadb:// is a Target::Mysql like mysql:// and the refusal is gone. Every command opens through Context::open, which calls kiseri_mysql::connect for a MySQL-family URL, so a mysql:// URL to MariaDB runs MariadbDialect (schema:generate needs it) and the commands that built the database now fail on a wrong host or password at connect. Context::connect (public) is async since v0.4.0 (owner pick, breaking) and goes through the same path. database:create, drop, and reset are unchanged (raw statements on a maintenance connection). tests/mysql.rs is one macro over both servers (against_mysql, against_mariadb) plus a mysql:// URL to MariaDB; test-pg, test-mysql, test-mariadb, and CI skip by module name. K151. Live run on MariaDB 11.4 with both schemes and on MySQL 8.4: migration:run, status, rollback, seed:run, sql, database:create, reset, and drop; no password in any output. No new public item, flag, key, or dependency."
    - id: 19
      title: TLS in the CLI for Postgres (RI-9)
      status: done
      note: "2026-12-21: the CLI reads a Postgres URL's sslmode (kiseri-cli/src/tls.rs): disable builds no connector; prefer (also the default, as in libpq) and require give PostgresDriverBuilder::tls a tokio-postgres-rustls connector that accepts any certificate; verify-full checks the bundled webpki-roots and is written to tokio-postgres as require (it does not know verify-full); allow, verify-ca, and other values are refused without echoing the URL. rustls 0.23 on ring, provider passed in; versions match what mysql_async locks. New direct dependencies on the postgres feature: tokio-postgres-rustls 0.14, rustls, webpki-roots (x509-cert and RustCrypto crates come with the first). K152. Live run against a throwaway postgres:18 with a self-signed certificate and hostssl only (require ok and encrypted, verify-full certificate error, disable refused by pg_hba, prefer encrypted) and against kiseri-pgsql-1 (require fails with server does not support TLS, prefer plain). Not run: verify-full against a CA-signed server. No flag, key, or public item."
    - id: 20
      title: Docs, validation, and release of v0.4.0
      status: partially-done
      note: "2026-12-21: docs and validation are done: the MariaDB page and the CLI, limitations, roadmap, FAQ, comparison, drivers, and dialect pages in both languages (the MariaDB snippets ran on MariaDB 11.4), the READMEs and PRODUCT.md, DR-4 and RI-9 landed, handover-00018. The v0.4.0 matrix rows are green: just verify, cargo hack, MSRV 1.90, the six database suites, deny, a no-verify publish dry-run (the verify build needs the 0.4.0 bump), and the docsite gates. The merge, the 0.4.0 version bump, the release notes move, and the tag wait for the owner (ship)."
    - id: 21
      title: Multi-table update and delete, explain, modify_end
      status: done
      note: "2026-12-21: update_table and delete_from take an array or a Vec of tables (new trait IntoWriteTables over IntoWriteTable); UpdateQueryNode.table became tables. explain(format, options) and modify_end on the select, insert, update, and delete builders; new ExplainNode and ExplainFormat, four explain hooks on DefaultQueryCompiler (MySQL and SQLite override them). Clause::MultiTableUpdate, MultiTableDelete, and ExplainFormat: Postgres and SQLite refuse the multi-table forms, SQLite refuses a format. K153 to K155. Kysely's 14 delete, 3 update, and 6 explain cases ported (a subquery in the update list is not built), snapshot tests on SQLite, Postgres, MySQL, and MariaDB; four conformance cases (explain, explain format and options, modify_end, multi-table writes) pass on SQLite, Turso, libSQL, Postgres, MySQL 8.4, and MariaDB 11.4 with no skip; Profile gained multi_table_writes, explain_format, and explain_options. merge has neither method, and modify_front on the query builders is not built."
    - id: 22
      title: A private root CA in the CLI's TLS
      status: done
      note: "2026-12-21: sslrootcert=<path> on postgres://, mysql://, and mariadb:// URLs (root_cert.rs: taken out of the URL, read once, a relative path against the config directory, an error that names the path and never the URL), and sslmode=verify-ca on Postgres (tls.rs, ChainOnly over WebPkiServerVerifier). MySQL and MariaDB get the roots through two new kiseri-mysql public items, MysqlDriverBuilder::root_certificate and connect_with (K157). Open: MySQL and MariaDB have no verify-ca, because mysql_async 0.37.1 does not honour verify_identity=false on rustls 0.23 (its check looks for the text NotValidForName, which NotValidForNameContext no longer prints); the live run showed it, and the v0.4.0 docs that said it worked are corrected. rustls-pki-types 1.16.0 has no pem feature (the PEM reader is in std and alloc), so the dependency is added with std. K156, K157. The MySQL verify-ca limit is issue-00011; the owner chose to ship it as is (C6 to C9)."
    - id: 23
      title: Docs, ledger close, validation, and release of v0.5.0
      status: done
      note: "2026-12-21: the docs and the ledger closed on docs/close-mysql-and-mariadb-plan: a Breaking entry in the release notes for the node fields (UpdateQueryNode.table is tables, and the explain and end-modifier fields on the four write and select nodes), issue-00010 resolved and archived, the MySQL verify-ca limit opened as issue-00011, handover-00019, K1 to K157 current, the plan archived. The release itself (version bump, tag, publish) is the coordinator's, through the ship skill, and is not recorded here. Validation of the whole plan is in handover-00019."
---

# Ship MySQL in v0.3.0, then MariaDB and the rest by v0.5.0

## Objective

The MySQL family (roadmap-00002 DR-5 MySQL and DR-4 MariaDB) and four parked improvements from roadmap-00003 (RI-9, RI-11, RI-12, RI-13) ship over four releases. MySQL comes first, and MariaDB and the rest follow (owner, 2026-12-20):

| Release | Ships | Branch and pull request |
| --- | --- | --- |
| v0.3.0 | `kiseri-mysql` with `MysqlDialect` and its driver on `mysql_async`; the write-path builders (`ignore`, `on_duplicate_key_update`, update and delete `limit` and `order_by`, `modify_column`, `add_index`, `unsigned`); the migrator on MySQL; the CLI on `mysql://`; actions pinned by SHA and a semver check in CI | `feat/mysql-and-mariadb-driver`, PR #71 |
| v0.3.1 | A fix: a `stream_as` decode error frees the connection | `fix/stream-decode-error-frees-connection` |
| v0.4.0 | `MariadbDialect` with `returning` on insert and delete, flavor detection, MariaDB in CI and in the CLI; the CLI reaches Postgres over TLS | `feat/mariadb-dialect` |
| v0.5.0 | Multi-table update and delete, `explain`, and `modify_end`; a private root CA in the CLI's TLS (issue-00010) | `feat/multi-table-writes-and-explain` |

The other databases move back one target each: DuckDB v0.6.0, MSSQL v0.7.0, ClickHouse v0.8.0, Neon v0.9.0 (R4). The boundary: no other database, no smol runtime for MySQL, no change to the migration table's schema.

## Current state (verified in the tree, 2026-12-20, `main` at `1fb1f7d`)

- **No MySQL code.** `crates/` holds `kiseri`, `kiseri-cli`, `kiseri-conformance`, `kiseri-libsql`, `kiseri-macros`, `kiseri-postgres`, `kiseri-sqlite`, `kiseri-turso`. No `kiseri-mysql` or `kiseri-mariadb` directory exists (`git grep kiseri-mariadb` is empty). The `kiseri-mariadb` placeholder on crates.io was removed by the owner (2026-12-20). The `kiseri-mysql` 0.0.0 placeholder is still reserved (`research/mysql.md`).
- **The migrator's SQL is Postgres- and SQLite-shaped.** `crates/kiseri/src/migration/migrator.rs:326-327` reads applied rows with `"name"` quoting and `cast("executed_at" as text)`. The insert at `:574` and the delete at `:596` quote with `"`. MySQL reads `"name"` as a string literal unless `ANSI_QUOTES` is on, and `cast(.. as text)` is a syntax error on both servers (`research/kysely-mysql.md`).
- **Non-transactional DDL is handled.** `run_step` skips the transaction when `supports_transactional_ddl()` is false (`migrator.rs:480`, `:533`). The adapter flags live in `crates/kiseri/src/dialect/dialect_adapter.rs:17-22`.
- **No MySQL builder surface.** No `ignore`, `on_duplicate_key_update`, `modify_column`, `add_index`, update or delete `limit`, `unsigned`, or `explain` exists. K34 and K80 left them out on purpose (`research/kysely-mysql.md`, section 4).
- **The compiler is closed.** `default_query_compiler.rs:99-209` has hooks for quoting, placeholders, escaping, `auto_increment`, immediate values, `check_clause`, and the default insert value. Backticks, `?`, and backslash doubling fit those hooks. Explain options, `create index .. using` placement, JSON path escaping, and `() values ()` need new ones (`research/kysely-mysql.md`, section 1).
- **Conformance.** `Profile` (`crates/kiseri-conformance/src/harness.rs:13-60`) has 13 fields. At least 12 cases fail on MySQL as written: `returning`, `on conflict`, `default values`, inline `references` (ignored by MySQL), `text` defaults and `unique` on `text`, transactional DDL, `insert_id` of a multi-row insert, `materialized` CTEs, and functional indexes (`research/kysely-mysql.md`, section 5).
- **CLI.** Features `postgres` and `sqlite` are default, `turso` and `libsql` are opt-in (`crates/kiseri-cli/Cargo.toml:28-32`). `Engine` has two variants (`crates/kiseri-cli/src/context.rs:406-494`). Postgres connects with `NoTls` (RI-9).
- **The Postgres pool.** It runs on `deadpool`'s core with Kiseri's own manager (`crates/kiseri-postgres/Cargo.toml:23`). `deadpool` is a workspace dependency already.
- **Ledgers.** K-rows end at K121 and D-rows at D75 (`architecture.md`). `## Unreleased` in `docsite/docs/0.x/en/releases.md` is empty. The workspace is at `0.2.0` and the MSRV is 1.90 (`Cargo.toml:6-8`).

Research: `research/mysql.md` (crate comparison; probes against MySQL 8.4.13 and 9.7 and MariaDB 10.11.20, 11.4.14, 11.8.10) and `research/kysely-mysql.md` (Kysely `5c32a230`, `src/dialect/mysql/`, 324 MySQL SQL expectations, 15 MariaDB departures). Both land in Phase 1.

## CLI root CA picks (2026-12-21)

| ID | Question | Pick |
| --- | --- | --- |
| C1 | How a CLI user names a private root CA | `sslrootcert=<path>` in the URL, as libpq reads it. No CLI flag or config key. A relative path resolves against the config directory. |
| C2 | `sslmode=verify-ca` | Supported: the chain is checked, the host name is not. |
| C3 | MySQL and MariaDB | The same `sslrootcert` parameter on `mysql://` and `mariadb://` URLs. |
| C4 | Release | v0.5.0, as Phase 22. |
| C5 | PEM parsing | A direct dependency on `rustls-pki-types` (already in the lockfile) with `features = ["std"]`: version 1.16.0 has no `pem` feature, and its PEM reader is part of `std`. Approved. |
| C6 | `verify-ca` on MySQL and MariaDB | Postgres only, shipped as is (2026-12-21, phase 22 review). `mysql_async` 0.37.1 ignores `verify_identity=false` on `rustls` 0.23, so `sslrootcert` there gives full verification. Documented and logged in issue-00010. |
| C7 | New public items in `kiseri-mysql` | `MysqlDriverBuilder::root_certificate` and `kiseri_mysql::connect_with` stay public (K157). |
| C8 | `sslrootcert` with a Postgres mode that does not check the certificate | Refused for `disable`, `prefer`, and `require`. |
| C9 | The `rustls-pki-types` features | `std` only, as C5 says. |

## Release picks (2026-12-20)

| ID | Question | Pick |
| --- | --- | --- |
| R1 | Versioning | Unchanged: below 1.0, a release that adds or changes API raises the minor number, and a fix raises the patch number (`releases.md`). So MariaDB is v0.4.0, not v0.3.1. |
| R2 | Release split | v0.3.0 MySQL, the write-path builders, RI-12, RI-13. v0.3.1 RI-11 (a fix). v0.4.0 MariaDB and RI-9. v0.5.0 multi-table writes, `explain`, `modify_end`. RI-12 and RI-13 change only CI, so they land before v0.3.0, and the semver check covers every release of this plan. |
| R3 | A MariaDB server under v0.3.0 | `MysqlDriver` reads the handshake and refuses a MariaDB server at connect with an error that names v0.4.0. No half-working mode. v0.4.0 lifts the refusal. |
| R4 | The other databases' targets | Each moves back after this plan: DuckDB v0.6.0, MSSQL v0.7.0, ClickHouse v0.8.0, Neon v0.9.0. roadmap-00002 and the docsite (roadmap page, drivers index, planned pages, in both languages) change in Phase 1. |
| R5 | Plan shape | One plan, phases grouped by release. Each release has its own branch and pull request from `main`, opened after the previous release merges, and ends with its own validation and release phase. |

## Owner picks (2026-12-20)

| ID | Question | Pick |
| --- | --- | --- |
| M1 | Crate shape | One crate, `kiseri-mysql`, with `MysqlDialect` and `MariadbDialect` over one driver. No `kiseri-mariadb`; the `crates/AGENTS.md` rule on driver crates stays. |
| M2 | Base crate | `mysql_async` 0.37 (`default-features = false`, `minimal-rust`): no C code, builds on 1.90, statement cache, row streaming, `TxOpts`. |
| M3 | Runtime | Tokio only, as `kiseri-libsql`. No smol support in this plan. |
| M4 | TLS | A `tls` feature, off by default, on `mysql_async`'s `rustls-tls` with `ring`. `deny.toml` allows `CDLA-Permissive-2.0` (`webpki-roots`). |
| M5 | Builder scope | Kysely's full MySQL surface: `ignore`, `on_duplicate_key_update`, `modify_column`, `add_index`, update and delete `limit` and `order_by`, `unsigned`, multi-table update and delete, `explain`, `modify_end`. Each one gets a K-row. Split across releases by R2: the write path in v0.3.0, the rest in v0.5.0. Index hints and `straight_join` stay out, because Kysely has neither. |
| M6 | `returning` on MariaDB | Allowed on `MariadbDialect` for insert and delete; update is refused at compile time. `MysqlDialect` refuses all three, as Kysely does. This is a K-row. |
| M7 | The migrator's SQL | Built from nodes, so quoting and casts follow the dialect. SQLite and Postgres SQL stays byte-identical, and snapshot tests prove it. |
| M8 | Server versions | CI runs MySQL 8.4 and 9.7, and, from v0.4.0, MariaDB 10.11, 11.4, and 11.8. MySQL 8.0 (end of life 2026-04-30) is unsupported. |
| M9 | Migration lock | Poll `get_lock(name, 0)` and read the result; never block (the Postgres rule from issue-00003). The name comes from the database name, cut to 64 characters. The lock dies with the session, and `Conn::reset()` frees it. |
| M10 | Non-transactional DDL | Today's behavior: no transaction, the row is written after the body (Kysely's behavior). The docs explain how to recover from a migration that failed halfway. The migration table's schema does not change. |
| M11 | Affected rows | `CLIENT_FOUND_ROWS` on: an update counts matched rows, as `mysql2` (Kysely's driver), Postgres, and SQLite do. |
| M12 | Flavor | The user picks the dialect, or Kiseri detects it from the handshake at connect. The user's pick always wins. Lands with MariaDB in v0.4.0 (R2); v0.3.0 refuses a MariaDB server (R3). |
| M13 | CLI feature | `mysql` is a default feature of `kiseri-cli`, as `postgres` and `sqlite` are. Release archives and the GHCR image include it. |
| M14 | `NO_BACKSLASH_ESCAPES` | The driver removes it from the session's `sql_mode` at connect, and the compiler doubles `\` as Kysely does. A `security-review` pass closes the phase. |
| M15 | Insert without columns | `insert into t () values ()`, valid on both servers. Kysely writes `default values`, a syntax error on both. This is a K-row. |
| M16 | roadmap-00003 items | RI-9 (CLI TLS for Postgres), RI-11 (`stream_as` decode error), RI-12 (release workflow hardening), and RI-13 (`cargo-semver-checks`) all ship in this plan, in the releases R2 names. |

## Open picks (all accepted as recommended, 2026-12-20)

| ID | Question | Pick |
| --- | --- | --- |
| P1 | How the user picks a flavor and how detection works (M12) | `MysqlDialect::new(driver)` and `MariadbDialect::new(driver)` for an explicit pick. `kiseri_mysql::connect(url)` opens a driver, reads the flavor from the first connection's handshake (`mysql_async` marks MariaDB there), and returns an `AnyMysqlDialect` enum over the two. Lands in v0.4.0. A pick that does not match the server only logs a `tracing` warning, since the user's pick wins. |
| P2 | The pool | `deadpool`'s core with Kiseri's own manager, as `kiseri-postgres` does. It is already in the lockfile, and it gives `max_size`, `wait_timeout`, and discard-on-drop under Kiseri's control. Rejected: `mysql_async::Pool`, whose recycling cannot mark a connection broken after a dropped future. |
| P3 | RI-9's TLS crate | `tokio-postgres-rustls` with `ring` and `webpki-roots`, the same TLS stack M4 brings, so the CLI ships one TLS stack. The CLI maps `sslmode=disable`, `prefer`, and `require` (no certificate check for `require`, as libpq does), and `verify-full` checks the certificate. Rejected: `postgres-native-tls`, which brings OpenSSL into the Linux archives. |
| P4 | RI-11's behavior | After a decode error, the stream drains the remaining chunks and frees the connection. A conformance case on every driver proves the connection comes back. Rejected: today's behavior, where the stream holds the connection until it is dropped. |

## Decisions

- **The driver owns each statement in a task.** `mysql_async` is not cancel-safe: a dropped query future leaves the connection out of step, and the next answer belongs to the earlier query (`research/mysql.md`, "Costs and traps"). Each statement runs in a task that owns the connection. `CancelStrategy::Cancel` sends `KILL QUERY <id>` from a second connection. A dropped future marks the connection broken, and the pool discards it.
- **Transaction control goes over the text protocol.** MySQL 8.4 refuses `begin`, `savepoint`, and `release savepoint` as prepared statements (error 1295). Compiled queries go over the binary protocol, where a second statement is rejected.
- **Session setup at connect.** `CLIENT_FOUND_ROWS` (M11), `sql_mode` without `NO_BACKSLASH_ESCAPES` (M14), `time_zone = '+00:00'`, and `utf8mb4`. `Conn::reset()` runs before a pooled connection is reused; it drops `GET_LOCK` locks, temp tables, and session variables, so the setup runs again after it.
- **Error codes.** Unique 1062, not null 1048, foreign key 1452, missing table 1146 on both servers; check constraint 3819 on MySQL and 4025 on MariaDB. `code()` returns the number as text.
- **`insert_id` of a multi-row insert is the first id** on both servers, not the last. A `Profile` field declares it, and the rustdoc says so.
- **The crate is built for both flavors from the start.** The compiler core, adapter, and introspector in v0.3.0 take a flavor internally, so v0.4.0 adds `MariadbDialect` without changing a public item of v0.3.0.
- **Kysely differences** get K-rows in the phase that lands them, numbered from K122: `() values ()` (M15), the polling lock (M9), `CLIENT_FOUND_ROWS` (M11), the session `sql_mode` (M14), the MariaDB refusal (R3), tokio only, and each builder method whose shape differs from Kysely; in v0.4.0, `returning` on MariaDB (M6) and the flavor (M12).
- **Emitted SQL.** SQLite and Postgres output does not change. Phase 3 proves it with snapshot tests taken before the change and compared after it.

## Execution rules

- One branch and one draft pull request per release (R5); the table in the Objective names them. One commit per phase with the message below, pushed to that release's pull request. Merging and tagging wait for the owner's word, through the `ship` skill.
- New public items end their doc comment with `Since v<x.y.z>.` for the release their phase sits in. A Kysely difference gets its K-row in the same commit.
- Docs land in the commit that changes behavior, in both languages, through the `clarity` skill. `node docsite/scripts/check-locales.mjs` passes after every phase that touches the docsite. Each release's notes move from `## Unreleased` to its version heading in its release phase.
- Gates per phase: `just verify`. `just test-sqlite` and `just test-pg` for phases that touch the core (3 to 5, 14, 21). `just test-mysql` from Phase 8, `just test-mariadb` from Phase 17. `just docsite-build` and `rumdl check .` for a docs change. A live CLI run against a scratch database for Phases 9, 18, and 19. `security-review` for Phases 4, 7, 9, 16, 18, and 19 (quoting, binding, connection strings, TLS).
- Ask before: a public API beyond what this plan names, a dependency beyond M2, M4, P3, and `cargo-semver-checks`, and any change to SQLite or Postgres SQL output.
- Phase 7 is the riskiest. Its undo is to drop the driver module and keep the compile-only dialect from Phase 6.

## Phases

### v0.3.0: MySQL

1. **Research, decision records, and the new release targets.**
   - **Lands.** `research/mysql.md` and `research/kysely-mysql.md`; `rust-drivers.md` points at them. A new D76 records M1 to M16, P1 to P4, and R1 to R5. roadmap-00002: DR-5 in progress for v0.3.0, DR-4 retargeted to v0.4.0, and the others moved back (R4). roadmap-00003 marks RI-9, RI-11, RI-12, and RI-13 as taken, each with its release. The docsite roadmap page, the drivers index, and the planned pages (MariaDB v0.4.0, DuckDB v0.6.0, MSSQL v0.7.0, ClickHouse v0.8.0, Neon v0.9.0) in both languages.
   - **Validation.** `rumdl check .`, `just docsite-build`, `check-locales.mjs`. Every claim D76 cites resolves in the research notes.
   - _Commit: `docs: record the MySQL research, picks, and release targets`._
2. **Release workflow hardening and semver checks** (RI-12, RI-13).
   - **Lands.** Every action in `.github/workflows/*.yml` is pinned to the SHA of its current tag, with the tag in a comment. The tap token moves to the one step that pushes. A `cargo semver-checks` job runs against the last release on crates.io and reports without blocking, since a breaking change below 1.0 raises the minor number.
   - **Validation.** `actionlint`. A `release.yml` dry run. The semver job's report on this branch.
   - _Commit: `ci: pin actions by SHA and check public API changes`._
3. **Migrator statements built from nodes** (M7).
   - **Lands.** `read_applied`, the insert, and the delete in `migrator.rs` are built from nodes instead of hand-quoted text. `executed_at` is read through a dialect hook, because the cast differs per dialect (`cast(.. as text)` on SQLite and Postgres, `cast(.. as char)` on MySQL). `current_schema()` goes behind the adapter.
   - **Validation.** Snapshot tests of the migrator's SQL on SQLite and Postgres, captured before the change, match byte for byte after it. `just test-sqlite`, `just test-pg`, `just test-turso`, and `just test-libsql` pass.
   - _Commit: `refactor(core): build the migrator's statements from nodes`._
4. **Compiler hooks and refusals for MySQL.**
   - **Lands.** New hooks on the default compiler: explain options (used in v0.5.0), `create index .. using` placement, JSON path member escaping, and the insert without columns (M15). New `Clause` variants for what a dialect refuses (the K81 pattern): `returning` per statement kind, `on conflict`, `full join`, `filter (where)`, and `materialized`. New adapter flags where the core needs them. A compile-only MySQL test compiler in `kiseri`'s tests ports Kysely's MySQL expectations for the existing builders.
   - **Validation.** Snapshot tests carry the SQL text and the parameters. Every existing SQLite and Postgres snapshot is unchanged. `security-review` covers the backslash escaping.
   - _Commit: `feat(core): add compiler hooks for MySQL`._
5. **MySQL write-path builders** (M5, part one).
   - **Lands.** Insert `ignore` and `on_duplicate_key_update`; update and delete `limit` and `order_by`; `modify_column` and `add_index` on `alter_table`; `unsigned` on a column. Each one has its node, its builder method, Kysely's tests ported, and its K-row. SQLite and Postgres refuse what they cannot run, through `Clause`.
   - **Validation.** Snapshot tests on all three compilers.
   - _Commit: `feat(core): add MySQL insert, update, delete, and alter table builders`._
6. **The `kiseri-mysql` crate and `MysqlDialect`.**
   - **Lands.** The crate `crates/kiseri-mysql` (approved in M1) with `MysqlDialect`: a compiler core with backticks, `?`, and backslash doubling, and MySQL's refusals. `MysqlAdapter` with `supports_transactional_ddl = false` and the polling `get_lock` lock (M9). `MysqlIntrospector` over `information_schema`. All three take a flavor internally (see Decisions). A `driver` feature on by default, as in `kiseri-sqlite` and `kiseri-postgres`.
   - **Validation.** `cargo hack check -p kiseri-mysql --each-feature`. Snapshot tests.
   - _Commit: `feat(mysql): add the MySQL dialect`._
7. **The MySQL driver.**
   - **Lands.** `MysqlDriver` (`connect(url)` and `builder(url)` with `max_size`, `wait_timeout`, `statement_cache_size`) on `mysql_async` and the pool from P2. It runs each statement in a task that owns its connection, cancels with `KILL QUERY`, and discards a connection after a dropped future. It sends transaction control as text, applies `TxOpts` isolation and read-only, runs the session setup, and streams rows. It decodes values with the `json`, `uuid`, and `jiff` features and maps the error codes. It refuses a MariaDB server at connect (R3). The `tls` feature (M4).
   - **Validation.** Unit tests. A smoke run against `compose.yaml`'s MySQL service, and the refusal against its MariaDB service. `security-review`.
   - **Undo.** Drop the driver module and keep Phase 6.
   - _Commit: `feat(mysql): add the MySQL driver on mysql_async`._
8. **Conformance and CI on MySQL.**
   - **Lands.** New `Profile` fields for each difference: `returning` per statement kind, transactional DDL, the first insert id, inline `references`, and functional indexes. A MySQL seed with `varchar` keys. A harness. `just test-mysql`. The `compose.yaml` services (MySQL 8.4 on 3306, MariaDB 11.4 on 3307) and `MYSQL_URL` and `MARIADB_URL` in `.env.example`, prepared on the owner's request (2026-12-20). A CI job with a matrix of MySQL 8.4 and 9.7 (M8).
   - **Validation.** The whole suite passes on both MySQL versions, and no case is skipped. SQLite, Postgres, Turso, and libSQL still pass.
   - _Commit: `test(conformance): run the suite on MySQL`._
9. **The CLI on MySQL.**
   - **Lands.** A `mysql` feature in the defaults (M13). `mysql://` URLs; `mariadb://` is recognized and refused with a message that names v0.4.0. An `Engine::Mysql` variant. `database:create`, `drop`, and `reset` work. The password is masked wherever the CLI prints a URL.
   - **Validation.** A live run of `migrate:up`, `migrate:status`, `migrate:rollback`, `db:seed`, and `sql` against a scratch database. `security-review`.
   - _Commit: `feat(cli): connect to MySQL`._
10. **Packaging `kiseri-mysql`.**
    - **Lands.** `publish = true`, license files, docs.rs metadata, and a README. The publish order in `crates/AGENTS.md`. `deny.toml` allows `CDLA-Permissive-2.0` (M4). The MSRV job covers the crate with and without `tls`.
    - **Validation.** `cargo publish --workspace --dry-run --locked` packages eight crates. `cargo deny check`. `cargo +1.90.0 check -p kiseri-mysql --all-features`.
    - _Commit: `chore(mysql): package kiseri-mysql for publishing`._
11. **Docsite and READMEs for MySQL.**
    - **Lands.** The MySQL page becomes a shipped page in both languages. Also updated: installation, the drivers index, migrations (non-transactional DDL and recovery, M10), limitations, roadmap, comparison, FAQ, the homepage copy, the CLI pages, and the release notes under `## Unreleased`. Every Rust snippet runs against MySQL.
    - **Validation.** `just docsite-build`, `check-locales.mjs`, and `rumdl check .`.
    - _Commit: `docs: document MySQL`._
12. **Agent docs sync and handover for v0.3.0.**
    - **Lands.** K-rows and D76 made current. `shape.md` (crates, commands, CI), `rust.md`, `crates/AGENTS.md`, and `index.md`. roadmap-00002 DR-5 landed. roadmap-00003 RI-12 and RI-13 landed. A handover. This plan's phases 1 to 13 marked done; the plan stays in `plans/`.
    - **Validation.** The index agrees with the tree. Every K-row cited in the code exists.
    - _Commit: `docs: record the MySQL release in the ledger`._
13. **Final validation and release of v0.3.0.** The test matrix's v0.3.0 rows over the tree as it stands, then the `ship` skill on the owner's word: merge PR #71, the release notes under `## v0.3.0`, the tag, and the crates.io publish. _Commit: the release commit `ship` makes._

### v0.3.1: the stream decode fix

14. **Release the connection after a `stream_as` decode error** (RI-11, P4).
    - **Lands.** A decode error drains the remaining chunks and frees the connection. A conformance case runs on every driver.
    - **Validation.** The new case passes on SQLite, Postgres, Turso, libSQL, and MySQL.
    - _Commit: `fix(core): free the connection after a stream decode error`._
15. **Docs, validation, and release of v0.3.1.** The rustdoc of `stream` and `running-queries/streams.md` in both languages, the release notes, roadmap-00003 RI-11 landed, and a handover. Then the matrix's core rows and `ship` on the owner's word. _Commit: `docs: record the stream decode fix`, then the release commit._

### v0.4.0: MariaDB

16. **`MariadbDialect` and flavor detection.**
    - **Lands.** `MariadbDialect`: `returning` on insert and delete, update refused (M6); the compiler differences (no `->` or `->>`, no `lateral`, no `for share`, no row alias in `on duplicate key update`, `create index if not exists`); the introspector's handling of MariaDB's text `NULL` default and lower-case column names; check constraint code 4025. The driver lifts the R3 refusal and detects the flavor; `kiseri_mysql::connect(url)` returns `AnyMysqlDialect` (P1). Each difference gets its K-row.
    - **Validation.** Snapshot tests for both flavors; MySQL snapshots unchanged. `security-review`.
    - _Commit: `feat(mysql): add the MariaDB dialect and flavor detection`._
17. **Conformance and CI on MariaDB.**
    - **Lands.** The MariaDB `Profile` and harness, `just test-mariadb`, and MariaDB 10.11, 11.4, and 11.8 in the CI matrix (M8).
    - **Validation.** The suite passes on all five servers, none skipped.
    - _Commit: `test(conformance): run the suite on MariaDB`._
18. **The CLI on MariaDB.**
    - **Lands.** `mariadb://` URLs; on `mysql://`, detection picks the flavor (P1).
    - **Validation.** A live run of the Phase 9 commands against MariaDB. `security-review`.
    - _Commit: `feat(cli): connect to MariaDB`._
19. **TLS in the CLI for Postgres** (RI-9, P3).
    - **Lands.** The CLI builds the Postgres driver with `PostgresDriverBuilder::tls` from the URL's `sslmode`, on `tokio-postgres-rustls`.
    - **Validation.** A live run against a Postgres container with a self-signed certificate under `require` and `verify-full`. `cargo deny check`. `security-review`.
    - _Commit: `feat(cli): connect to Postgres over TLS`._
20. **Docs, validation, and release of v0.4.0.** The MariaDB page shipped in both languages, the CLI pages (URLs, TLS), the drivers index, roadmap, limitations, and release notes. Agent docs: K-rows, roadmap-00002 DR-4 landed, roadmap-00003 RI-9 landed, a handover. Then the matrix's v0.4.0 rows and `ship` on the owner's word. _Commit: `docs: document MariaDB and Postgres TLS in the CLI`, then the release commit._

### v0.5.0: the rest of the MySQL builder surface

21. **Multi-table update and delete, `explain`, `modify_end`** (M5, part two).
    - **Lands.** Multi-table update and delete (`update a, b set ..`, `delete a from a join b ..`); `explain` with format and analyze options on select, insert, update, and delete builders; `modify_end` on the query builders. Each one has its K-row.
    - **Validation.** Snapshot tests on all four compilers. `explain` runs on SQLite, Postgres, MySQL, and MariaDB in the suite.
    - _Commit: `feat(core): add multi-table writes, explain, and modify_end`._
22. **A private root CA in the CLI's TLS** (issue-00010, picks C1 to C4).
    - **Lands.** `sslrootcert=<path>` in a `postgres://` URL (C1): the CLI takes it out of the URL before `tokio-postgres` sees it, reads the PEM file once, and adds its certificates to the `verify-full` root store next to `webpki-roots`. `sslmode=verify-ca` (C2): the chain is checked against the same store and the host name is not. The same `sslrootcert` on a `mysql://` or `mariadb://` URL (C3), handed to `mysql_async` through `OptsBuilder`. PEM parsing through `rustls-pki-types`, already in the lockfile (1.16.0 has no `pem` feature; the reader is part of `std`); the owner approved the direct dependency (2026-12-21). An unreadable or empty file fails with an error that names the path and never the URL's password. A K-row if the CLI's URL handling differs from Kysely's (it has no CLI, as K141 and K152).
    - **Validation.** Unit tests for the URL rewrite and each mode. A live run against a throwaway Postgres and MySQL container with a certificate from a private CA: `verify-full` and `verify-ca` connect with `sslrootcert`, fail without it, and `verify-full` fails on a host name the certificate lacks while `verify-ca` connects. `cargo deny check`. `security-review`.
    - _Commit: `feat(cli): verify TLS against a private root CA`._
23. **Docs, ledger close, validation, and release of v0.5.0.** The CLI configuration page (`sslrootcert`, `verify-ca`) in both languages, issue-00010 closed, and the query builder pages and release notes in both languages; K-rows, `index.md`, and a handover; the plan moves to `archive/`. Then the full matrix and `ship` on the owner's word. _Commit: `docs: close the MySQL and MariaDB plan`, then the release commit._

## Test matrix

Each release phase runs the rows its release touches; Phase 23 runs them all.

| What | How | Green |
| --- | --- | --- |
| Gates | `just verify` (fmt, check, clippy `-D warnings`, nextest) | 0 warnings, all green |
| Features | `cargo hack check --workspace --each-feature` | Every feature set builds |
| MSRV | `cargo +1.90.0 check --workspace --all-features` | Builds |
| SQL snapshots | Snapshot tests per dialect (SQLite, Postgres, MySQL; MariaDB from v0.4.0) | SQLite and Postgres byte-identical to `main` before Phase 3; MySQL expectations ported from Kysely |
| SQLite family | `just test-sqlite`, `just test-turso`, `just test-libsql` | Every case passes |
| Postgres | `just test-pg` | Every case passes |
| MySQL | `just test-mysql`; CI on MySQL 8.4 and 9.7 | Every case passes, none skipped |
| MariaDB (v0.4.0 on) | `just test-mariadb`; CI on MariaDB 10.11, 11.4, and 11.8 | Every case passes, none skipped |
| CLI | Live runs on MySQL (v0.3.0), MariaDB and Postgres over TLS (v0.4.0) against scratch databases | Migrations, seeds, `sql`, and `database:*` behave; secrets are masked |
| Supply chain | `cargo deny check`, `cargo audit` | Clean, or each ignore approved by the owner |
| Publish | `cargo publish --workspace --dry-run --locked` | Eight crates package |
| Semver | `cargo semver-checks` against the last release | Report read; the breaking changes are in the release notes; v0.3.1 has none |
| Docsite | `just docsite-build`, `check-locales.mjs`, `rumdl check .` | Green |
| Security | `security-review` over quoting, binding, connection strings, and TLS | No critical or high finding open |
| E2E | n/a: Kiseri is a library and CLI with no UI; the CLI runs above cover it | — |

## Explicitly out of scope

- **Smol for MySQL.** `mysql_async` needs tokio. The only way around it is a private runtime entered per poll, which works but is fragile (M3).
- **MySQL 8.0 and MariaDB before 10.11.** Both are end of life (M8).
- **The SQLx-style `success` column.** It changes the migration table on every database (M10).
- **Index hints and `straight_join`.** Kysely has neither.
- **Other databases** (DuckDB, MSSQL, ClickHouse, Neon). They keep their order in roadmap-00002, moved back by R4.
- **RI-7 (Windows) and RI-8 (views, schemas, types).** Both stay parked.
