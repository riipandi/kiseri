---
title: "Audit: whole system"
status: approved
created_at: 2026-12-29T03:02:26+07:00
updated_at: 2026-12-29T03:36:43+07:00
completed_at: null
scope:
    type: system
    feature: null
    paths:
        - crates/kiseri
        - crates/kiseri-macros
        - crates/kiseri-sqlite
        - crates/kiseri-postgres
        - crates/kiseri-mysql
        - crates/kiseri-mssql
        - crates/kiseri-clickhouse
        - crates/kiseri-turso
        - crates/kiseri-libsql
        - crates/kiseri-duckdb
        - crates/kiseri-cli
        - crates/kiseri-conformance
        - Cargo.toml
        - deny.toml
    exclusions:
        - docsite (human docs, not a crate)
        - examples (runnable samples, not published crates)
        - packaging and CI workflows except as supply-chain context
stack:
    languages: [Rust]
    frameworks: []
    datastores: [SQLite, Postgres, MySQL, MariaDB, SQL Server, ClickHouse, Turso, libSQL, DuckDB]
repo:
    branch: "chore/whole-crate-audit"
    commit: "f8437d5"
    working_tree_clean: false
environment:
    executed: [just-verify, sqlite-suite, turso-suite, duckdb-suite, postgres-suite, pgbouncer-suite, mysql-suite, mariadb-suite, mssql-suite, clickhouse-suite, libsql-suite, turso-sync-suite, cargo-hack-each-feature, dependency-scan, secret-scan, dependency-direction, mysql-second-statement-probe, mariadb-second-statement-probe, ddl-compile-probe, cli-url-error-probe, json-path-compile-probe]
    not_run: [msrv-1.90, neon, race-detector]
baseline:
    build: pass
    tests: pass
    lint: pass
    dependency_scan: pass
    secret_scan: pass
    race_detector: not_available
findings:
    total: 10
    by_severity: { critical: 0, high: 0, medium: 3, low: 5, info: 2 }
    by_status:
        { open: 10, fixed: 0, deferred: 0, wont_fix: 0, false_positive: 0 }
    verified: 10
    unverified: 0
cleanup_candidates: 2
optimization_opportunities: 0
open_questions: 0
tests_added: 0
standards: [OWASP Top 10:2021, Rust API Guidelines, project contracts in rust.md]
generated_by: deep-audit
---

# Audit: whole system

## Executive summary

- The workspace gate is green on `f8437d5`: format, check, clippy, nextest, doctests, rustdoc, `cargo deny`, `cargo hack check --workspace --each-feature`, the embedded suites, every compose server suite, and Turso sync all passed. Identifier quoting, value binding, and the `sql::raw` / `AssertSqlSafe` gate held under review. No critical or high finding was confirmed.
- Findings: 0 critical, 0 high, 3 medium, 5 low, 2 info. All ten are verified.
- Fix first: the MySQL and MariaDB text-protocol path runs a second statement; a MySQL URL parse error prints a query-parameter value; several DDL builders bind parameters even though a schema statement is documented to take none.

## Scope and flow inventory

Flows audited:

1. Builder -> compiler -> bound parameters (SQL injection, identifier quoting, function names, JSON paths, DDL immediates).
2. Raw SQL helpers (`sql::raw`, `AssertSqlSafe`) and every production call site.
3. Executor, transactions, streams, cancellation, and dropped futures.
4. Migrator lock, migration SQL, checksums, and `AssertSqlSafe` of file text.
5. Driver pools, worker threads, TLS, error text, and secret masking.
6. CLI: URL parsing, `.env` / `kiseri.toml`, destructive guards, runner hand-off, `schema:generate`.
7. Proc macros: `FromRow`, `Table`, `migrations!`, `seeds!`.
8. Dependency graph, `cargo deny`, pinned crates, and known issues already in the ledger.

Trust boundaries: caller values and identifiers; raw SQL the caller marks safe; migration files as trusted developer input; database URLs and TLS; CLI runner binaries.

Known ledger items, unchanged by this tree: issue-00002, issue-00009, issue-00011, issue-00012, issue-00014. Test credentials in `.env.example`, `compose.yaml`, and CI are throwaway values (`rules.md`). Settled TLS choices: Postgres `sslmode` `prefer` / `require` accept any certificate as libpq does (K152); MSSQL `trust_server_certificate` is opt-in (K192); SQL Server raw SQL may hold a second statement (K193). D31 currently leaves `migration:rollback` unguarded.

## Baseline

Recorded 2026-12-29 on `f8437d5`, branch `chore/whole-crate-audit`.

- `just verify`: exit 0. `cargo fmt --all --check`, `rumdl fmt --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, nextest, doctests, `cargo doc`, and `cargo deny check` all passed. nextest: 2081 passed, 1140 skipped (server tests ignored while compose was down), 0 failed. Doctests: 144 passed, 2 ignored, 0 failed.
- Embedded suites: `just test-sqlite` 183 passed, 1 ignored; `just test-turso` 293 passed, 6 ignored (`tests/sync.rs`); `just test-duckdb` 207 passed.
- Server suites, compose healthy: `just test-pg` 636 passed, 0 failed (first run failed because `DATABASE_URL` was unset; the rerun passed). `just test-pgbouncer` 103 passed. `just test-mysql` 230 passed. `just test-mariadb` 129 passed. `just test-mssql` 219 passed. `just test-clickhouse` 189 passed. `just test-libsql` 159 passed. `just test-turso-sync` 10 passed.
- `cargo hack check --workspace --each-feature`: 94 of 94 checks finished; the log holds no `error:` or `FAILED`.
- `cargo deny check`: exit 0. Advisories, bans, licenses, and sources ok. `multiple-versions = "warn"` prints duplicate-version warnings. `cfg_block` 0.1.1 warns `no-license-field`; its packaged manifest has `license-file = "LICENSE"`.
- `cargo audit`: exit 1 only on the two advisories already ignored in `deny.toml`. `RUSTSEC-2026-0258` (`h2` 0.3.27, low, unbounded empty DATA frames, patched in `>=0.4.16`) is reached only through `hyper` 0.14 from `kiseri-libsql` and `libsql`. `RUSTSEC-2026-0543` (`chrono` 0.4.46, unmaintained, no patched version) is reached from `arrow` through `duckdb`. Keep both ignores until those upstream crates move.
- Secret scan: `crates/` has no leaks. History scan (371 commits) flagged the MSSQL sample password in the driver guide and the throwaway CI/compose credentials. Those are documentation samples and settled test values, not findings. A whole-tree scan also hits `target/`, `docsite/doc_build/`, and a gitignored local Neon env file.
- Dependency direction: `kiseri` normal deps are `futures-core`, `sha2`, and `thiserror`. Turso and libSQL depend on `kiseri-sqlite` with default features off. Every `crates/*` member sets `[lints] workspace = true`. `unsafe_code` is `forbid` workspace-wide; production sources contain no `unsafe` block.
- Locked driver versions reviewed: `mysql_async` 0.37.1, `tokio-postgres` 0.7.19, `tiberius` 0.13.0, `clickhouse` 0.15.3, `rusqlite` 0.44.0, `libsql` 0.10.0, `turso` 0.9.0-pre.10, `duckdb` 1.20001.0, `deadpool` 0.13.1, `hyper` 0.14.32 and 1.13.1, `h2` 0.3.27 only, `chrono` 0.4.46, `rustls` 0.23.49.
- Race detector: not available. Stable 1.100.0 rejects `-Zsanitizer=thread`; nightly needs `-Zbuild-std`; Miri is not installed. Nothing was installed for this audit.
- MSRV: `cargo +1.90.0` was not run. The 1.90 toolchain is not installed (`1.88`, `1.100.0`, `1.101.0`, stable, nightly are).
- Neon: `just test-neon` was not run. It needs a local Neon env file and is a by-hand suite, never CI.

## Findings

| ID | Severity | Category | Location | Title | Evidence | Status |
| --- | --- | --- | --- | --- | --- | --- |
| F-01 | medium | security (A03) / defect | `crates/kiseri-mysql/src/driver.rs:194` | MySQL and MariaDB text protocol runs a second statement | verified | open |
| F-02 | medium | security (A09) | `crates/kiseri-mysql/src/error.rs:185` | MySQL URL parse error prints a query-parameter value | verified | open |
| F-03 | medium | defect | `crates/kiseri/src/schema/column_definition_builder.rs:177` | Several DDL builders bind parameters | verified | open |
| F-04 | low | security (A09) | `crates/kiseri-cli/src/url.rs:560` | `mask_url` leaves `password=` after `#` when no `&` follows | verified | open |
| F-05 | low | security (A01) | `crates/kiseri-macros/src/migrations.rs:42` | `migrations!` and `seeds!` follow `..`, absolute paths, and symlinks | verified | open |
| F-06 | low | security (A04) | `crates/kiseri-cli/src/migration/mod.rs:66` | `migration:rollback` has no remote confirmation | verified | open |
| F-07 | low | hygiene | `crates/kiseri-libsql/src/driver.rs:635` | Two production `expect` calls have no `INVARIANT` comment | verified | open |
| F-08 | info | stale | `crates/kiseri/tests/sql_injection.rs:1` | Skip list and `rust.md` line numbers are stale | verified | open |
| F-09 | info | defect | `crates/kiseri/src/operation_node/json_path_leg_node.rs:11` | Public JSON array location is not checked as an integer | verified | open |
| F-10 | low | security (A09) | `crates/kiseri-cli/src/tls.rs:92` | CLI `sslmode` error prints the unsupported value | verified | open |

### F-01 MySQL and MariaDB text protocol runs a second statement

- **Category**: security / defect
- **Location**: `crates/kiseri-mysql/src/driver.rs:194`, `:217`, `:387`, `:487`; profile `crates/kiseri-mysql/tests/conformance.rs:63` and `conformance_mariadb.rs:65`; conformance case `crates/kiseri-conformance/src/cases.rs:1277`; docs `docsite/docs/0.x/en/guide/drivers/official/mysql.md:315`; K138
- **Problem**: A compiled query with no parameters whose first word is `begin`, `start`, `commit`, `rollback`, `savepoint`, `release`, `lock`, or `unlock` goes over `mysql_async`'s text protocol (`query_drop`). `mysql_async` 0.37.1 sets `CLIENT_MULTI_STATEMENTS` (`opts/mod.rs:1158`). `query_drop` drains every result set (`queryable/query_result/mod.rs:370`). The binary path (`exec_iter`) rejects a second statement. The MySQL and MariaDB profiles set `rejects_second_statement: true`, and the docs say a built query rejects a second statement. The conformance case uses `create view ...; drop table spell`, which takes the binary path, so the suite stays green.
- **Scenario**: On compose MySQL 8.4, create `audit_keep_f8437d5`, then run `sql::raw("select 1; drop table audit_keep_f8437d5")`. The call fails and the table remains. Recreate the table and run `sql::raw("rollback; drop table audit_keep_f8437d5")`. The call returns `Ok` and the table is gone. The same pair on compose MariaDB 11.4: binary keeps the table, text drops it.
- **Impact**: Raw SQL is trusted text, so this is not an injection of untrusted input by itself. It does break the documented contract that MySQL and MariaDB reject a second statement, and a caller who relies on that guard can lose a table. MariaDB shares the driver.
- **Evidence**: verified. Live probe 2026-12-29: MySQL `BINARY_SECOND_STATEMENT err=true table_exists=true`, `TEXT_SECOND_STATEMENT ok=true err=None table_exists=false`. MariaDB `MARIADB_BINARY err=true table_exists=true`, `MARIADB_TEXT ok=true err=None table_exists=false`.
- **Fix**: Before sending text-protocol SQL, refuse any text that is not exactly one allowed control statement (after the `release` to `release savepoint` rewrite). Keep transaction control on the text protocol, because MySQL refuses to prepare those statements (error 1295). Add a driver test for `rollback; drop table ...` on MySQL and MariaDB.
- **Confidence**: high
- **Status**: open

### F-02 MySQL URL parse error prints a query-parameter value

- **Category**: security
- **Location**: `crates/kiseri-mysql/src/error.rs:185`; `mysql_async` 0.37.1 `src/error/mod.rs:89`; CLI printer `crates/kiseri-cli/src/lib.rs:136`; K139
- **Problem**: `map_error` wraps every non-server `mysql_async` error as `Error::Driver`, whose `Display` is `driver error: {0}`. `mysql_async` formats a bad URL parameter as `Invalid value `{value}' for connection URL parameter `{param}'`. The CLI prints that text. K139 says the connection string never appears in an error. The CLI error type says no variant ever holds a secret. The connect test `a_mysql_or_mariadb_url_fails_at_connect_and_never_shows_its_password` covers a userinfo password on a refused port, not a query-parameter parse error.
- **Scenario**: `kiseri --database-url 'mysql://kiseri:kiseri@127.0.0.1:3306/kiseri_test?require_ssl=SECRETPW' sql 'select 1'` exits 1 and prints `error: driver error: URL error: `Invalid value `SECRETPW' for connection URL parameter `require_ssl''`. The same marker appears for `verify_identity=SECRETPW` and for a `mariadb://` URL with `require_ssl=SECRETPW`.
- **Impact**: A query value the caller put in the URL, including a secret written as a query parameter, reaches stderr and any log that captures it (CWE-209).
- **Evidence**: verified. Live CLI run 2026-12-29 against `target/debug/kiseri`; stderr contained the probe marker for MySQL `require_ssl`, MySQL `verify_identity`, and MariaDB `require_ssl`. Postgres `connect_timeout=SECRETPW`, MSSQL `encrypt=SECRETPW`, and ClickHouse `unknown=SECRETPW` did not print the marker.
- **Fix**: Map a MySQL URL parse error to a message that names the parameter and omits the value. Add a CLI or driver test that a bad `require_ssl` or `verify_identity` value does not print the value, on MySQL and MariaDB.
- **Confidence**: high
- **Status**: open

### F-03 Several DDL builders bind parameters

- **Category**: defect
- **Location**: `crates/kiseri/src/schema/column_definition_builder.rs:177` (`check`), `:188` (`generated_always_as`); `create_table_builder.rs:179` (`add_check_constraint`), `:224` (`modify_front`), `:234` (`modify_end`); compiler `default_query_compiler.rs:1468`, `:1495`, `:1553`, `:1582`, `:1667`, `:2175`; contract `rust.md` line 31 and `docsite/docs/0.x/en/guide/schema/tables.md:72`
- **Problem**: `default_to` and a partial index `and_where` rewrite values to immediates (`create_index_builder.rs` `ImmediateValues`). `check`, `generated_always_as`, `add_check_constraint`, `modify_front`, and `modify_end` pass the expression through the ordinary value printer, so a value becomes `?` and a bound parameter. The docs say the parameter list of a schema statement is always empty.
- **Scenario**: Compile `create_table("spell").add_column_with("age", "integer", |col| col.check(sql::val("x'; drop table spell; --")))`. The compiler returns `create table "spell" ("age" integer check (?))` with the hostile text in `parameters`. `generated_always_as(sql::val(1))` compiles `generated always as (?)`. Table `add_check_constraint("age_ok", sql::val(1))` compiles `constraint "age_ok" check (?)`. `modify_end(sql::val("strict"))` compiles `create table "spell" ("id" integer) ?`. SQLite then rejects `check (?)` with `parameters prohibited in CHECK constraints`.
- **Impact**: Not SQL injection: the value stays bound. `compile()` succeeds for DDL the engine will not run, which contradicts the documented contract and the pattern already used by `default_to`.
- **Evidence**: verified. Scratch compile probe and `sqlite3` 2026-12-29.
- **Fix**: Rewrite values in those expressions to immediates, as `create_index_builder.rs` `ImmediateValues` does, and refuse a list of values with `Error::InvalidImmediateValue`. Add SQL snapshot tests that the parameter list is empty.
- **Confidence**: high
- **Status**: open

### F-04 `mask_url` leaves `password=` after `#` when no `&` follows

- **Category**: security
- **Location**: `crates/kiseri-cli/src/url.rs:558`
- **Problem**: `mask_query` splits the query only on `&`. The comment says a `#` is not a delimiter, so a secret written after one stays hidden. That holds when `password=` is its own `&` pair (`?x=1#&password=SECRETPW`, covered by a test). When the fragment is `?x=1#password=SECRETPW`, the only pair key is `x=1#password`, which is not `password`, so the value stays visible. `mask_token` already treats `#` as a delimiter.
- **Scenario**: Print a URL of the form `postgres://h/db?x=1#password=SECRETPW` through `mask_url`. A replica of `mask_query` returns the same text with `SECRETPW` still present. The control `...?x=1#&password=SECRETPW` is masked.
- **Impact**: Low. The printed form can show a `password=` value that sits in a fragment. Userinfo passwords are still masked.
- **Evidence**: verified by reading `mask_query` and by a replica of the same split rules. `mask_url` is `pub(crate)`, so the replica is the executable check.
- **Fix**: Split query pairs on `&` and `#`, matching `mask_token`. Add the `#password=` case to `masking_hides_a_password_that_holds_url_delimiters`.
- **Confidence**: high
- **Status**: open

### F-05 `migrations!` and `seeds!` follow `..`, absolute paths, and symlinks

- **Category**: security
- **Location**: `crates/kiseri-macros/src/migrations.rs:42`, `:115`; `crates/kiseri-macros/src/seeds.rs:27`, `:77`; runtime `crates/kiseri/src/migration/source.rs:36`
- **Problem**: The macros join `CARGO_MANIFEST_DIR` with the caller-supplied folder and keep `.sql` / `.rs` files for which `Path::is_file()` is true. `Path::join` accepts `..` and an absolute path. `is_file()` follows a symlink. The same `is_file()` follow is in runtime `read_sql_dir`.
- **Scenario**: A crate writes `migrations!("../outside")` or points the folder at a symlink. The macro embeds or mounts files from outside the crate. The crate author controls the macro argument, so this is compile-time inclusion, not a remote read.
- **Impact**: Low. A mistaken or hostile path in the crate being compiled can embed files the author did not mean to ship. Runtime folder reads have the same symlink follow.
- **Evidence**: verified by reading the join and `is_file` sites. No live embed of an outside file was run.
- **Fix**: Resolve the folder, refuse a path that leaves the crate root after normalization, and skip or refuse a symlink. Apply the same rule to `read_sql_dir` if runtime folders should stay inside the project.
- **Confidence**: high
- **Status**: open

### F-06 `migration:rollback` has no remote confirmation

- **Category**: security / operability
- **Location**: `crates/kiseri-cli/src/migration/mod.rs:66`; `cli.rs:161`; compare `migration:reset` at `migration/mod.rs:95` and `guard.rs:12`; D31
- **Problem**: `reset`, `fresh`, `database:drop`, and `database:reset` call `guard::confirm` and take `--force`. `migration:rollback` undoes the last batch, N steps, or everything after a named migration, and asks for neither. D31 currently records that `migration:rollback` is not guarded.
- **Scenario**: Against a database that is not local, `kiseri migration:rollback` runs without typing the database name. The same host requires confirmation for `migration:reset`.
- **Impact**: Low. Rollback is destructive. D31 left it unguarded on purpose; this finding asks whether that record should change. Local databases already skip confirmation.
- **Evidence**: verified by reading the command match, the clap flags, and D31.
- **Fix**: Give `migration:rollback` the same `--force` and remote confirmation as `migration:reset`, and amend D31. The owner approved this on 2026-12-29.
- **Confidence**: high
- **Status**: open

### F-07 Two production `expect` calls have no `INVARIANT` comment

- **Category**: hygiene
- **Location**: `crates/kiseri-libsql/src/driver.rs:635`; `crates/kiseri/src/schema/alter_table_builder.rs:533`
- **Problem**: `rust.md` requires `// INVARIANT: ...` on a production `expect`. The pool `Held` derefs in Postgres (`driver.rs:216`), MySQL (`driver.rs:329`), and SQL Server (`driver.rs:330`) carry that comment. These two do not: `expect("a step was just set")` after the stream sets `this.step`, and `expect("add_index sets the node")` in `AlterTableAddIndexBuilder::index`. ClickHouse `decode.rs:721` `expect` sits inside `#[cfg(test)]`.
- **Scenario**: No panic was reproduced. Both look like true invariants. The contract is the comment.
- **Impact**: Low. A later reader cannot see why the panic is allowed.
- **Evidence**: verified by reading both sites and grepping production `INVARIANT` comments.
- **Fix**: Add the `INVARIANT` comment at each site, or replace the `expect` with an error if the invariant is not actually guaranteed.
- **Confidence**: high
- **Status**: open

### F-08 Skip list and `rust.md` line numbers are stale

- **Category**: stale
- **Location**: `crates/kiseri/tests/sql_injection.rs:1`; `.agents/docs/rust.md:32` and `:45`
- **Problem**: `sql_injection.rs` still says the Kysely JSON-path injection cases are skipped pending the helpers. `json_traversal.rs` already compiles hostile member keys, and a live compile of `.key("it's \\ \"; drop table wizard; --")` keeps the text inside the quoted path. `rust.md` cites the migrator's `AssertSqlSafe` at `migrator.rs:685`; the call is at `:722`. The same paragraphs say to keep that the only such site; production `AssertSqlSafe` also appears in dialect introspectors and adapters, ClickHouse `bind.rs:139`, CLI `session.rs` `user_sql:91`, `introspection::query:157`, and the migrator's `current_timestamp` node at `migrator.rs:654`.
- **Scenario**: A later audit treats the skip list as proof that JSON paths are untested, or looks for the migrator gate at the old line.
- **Impact**: Info. The sanitizer is present; the records are wrong.
- **Evidence**: verified by reading the files and compiling the hostile key.
- **Fix**: Update the skip list, the line number, and the "only such site" sentences so they match the tree.
- **Confidence**: high
- **Status**: open

### F-09 Public JSON array location is not checked as an integer

- **Category**: defect
- **Location**: `crates/kiseri/src/operation_node/json_path_leg_node.rs:7`; compiler `default_query_compiler.rs:2125`; builder `json_path_builder.rs:100`
- **Problem**: `JsonPathLegNode` is public, with a public `value: String`. The builder's `at(i64)` and `at_from_end(u32)` write a safe position. The compiler writes an `ArrayLocation` through `sanitize_string_literal` and does not require an integer.
- **Scenario**: Compile a hand-built `ArrayLocation` whose text is `0]' or '1'='1`. SQLite SQL is `select "profile"'$[0]'' or ''1''=''1]' as "x" from "wizard_metadata"` with an empty parameter list. Quotes are doubled, so the text stays inside the SQL string. The path is no longer an array index.
- **Impact**: Info. No SQL breakout. A caller who builds the node by hand can change the path meaning.
- **Evidence**: verified. Compile probe 2026-12-29.
- **Fix**: When writing an `ArrayLocation`, accept only an integer or `#-` plus digits; otherwise return an error. Optional, because the builder already does this.
- **Confidence**: high
- **Status**: open

### F-10 CLI `sslmode` error prints the unsupported value

- **Category**: security
- **Location**: `crates/kiseri-cli/src/tls.rs:90`; test `tls.rs:298`
- **Problem**: An unsupported `sslmode` returns `CliError::config` with `sslmode {other:?} is not supported`. The existing test `allow_and_unknown_values_are_refused_without_the_url` puts the probe marker in the userinfo password and checks that password is hidden; it does not put the marker in the `sslmode` value. The CLI error type says a URL appears with its password masked.
- **Scenario**: `kiseri --database-url 'postgres://kiseri:kiseri@127.0.0.1:5432/kiseri_test?sslmode=SECRETPW' sql 'select 1'` exits 1 and prints `error: sslmode "SECRETPW" is not supported: use `disable`, `prefer`, `require`, `verify-ca`, or `verify-full` (`allow` is not supported)`.
- **Impact**: Low. `sslmode` is a mode name, not a password field. A caller who writes a secret as the `sslmode` value still sees it on stderr (CWE-209). Postgres `connect_timeout`, MSSQL `encrypt`, and ClickHouse unknown parameters did not echo the marker.
- **Evidence**: verified. Live CLI run 2026-12-29 against `target/debug/kiseri`; stderr contained the probe marker.
- **Fix**: Name the allowed modes and omit the rejected value. Extend `allow_and_unknown_values_are_refused_without_the_url` so the `sslmode` value itself is the marker.
- **Confidence**: high
- **Status**: open

## What held

- Values in ordinary queries are bound. Identifiers go through dialect quoting (`sanitize_identifier` doubles the wrapper). Function names are allowlisted. JSON member keys are escaped. A hostile member key stayed inside the quoted path.
- `sql::raw` accepts a `'static` literal or `AssertSqlSafe`; a `String` is a compile failure. Production `AssertSqlSafe` sites wrap crate-owned SQL, migration file text, or CLI user SQL.
- CLI `mask_url` hides userinfo passwords. `Token` `Debug` prints `***`. The runner uses `Command::new` without a shell. Unknown or looser TLS modes are refused. `schema:generate` refuses to overwrite a file it did not write, and generated names go through identifier, literal, or comment escaping. `.env` parse errors omit values. libSQL refuses userinfo without echoing the token.
- Driver `Debug` impls omit passwords and URLs. MSSQL `trust_server_certificate` is an explicit opt-in. ClickHouse warns on stderr when a password would travel in clear text to a non-local host. Postgres, SQL Server, and ClickHouse parse errors did not echo the probe marker.
- `just verify`, the embedded SQLite, Turso, and DuckDB suites, every compose server suite, Turso sync, `cargo hack check --each-feature`, and `cargo deny` passed.

## Accepted risks and known ledger items

- `deny.toml` ignores `RUSTSEC-2026-0258` and `RUSTSEC-2026-0543` with recorded reasons. `cargo audit` still exits 1 on those two.
- Duplicate crate versions are warnings. `ring` and `aws-lc-rs` both appear because `kiseri-mssql` is allowed `aws-lc-sys`.
- issue-00002 (SQLite copy of values of 1 MiB and up), issue-00009 (CLI refuses `libsql://` and `https://`), issue-00011 (`mysql_async` ignores `verify_identity=false`), issue-00012 (DuckDB macOS linker warnings), issue-00014 (a replaced column read under the old name behind a pooler). None of these changed in this tree.
- D31 leaves `migration:rollback` unguarded. F-06 asks whether that record should change.

## Cleanup candidates

| Item | Type | Evidence of non-use | Confidence | Proposal | Status |
| --- | --- | --- | --- | --- | --- |
| `sql_injection.rs` skip list for JSON paths | stale | `json_traversal.rs` already covers hostile keys | high | Update the header; see F-08 | open |
| `rust.md` migrator `AssertSqlSafe` line and "only such site" | stale | `migrator.rs:722`; other production sites listed in F-08 | high | Correct the contract text | open |

## Optimization opportunities

None measured. issue-00002 already holds the SQLite large-value copy, with its trigger.

## Decisions log

- 2026-12-29: the owner approved plan-00024 and every recommendation. D6: `migration:rollback` takes `--force` and `guard::confirm`, amending D31. Phase 1 runs in a new session.

## Coverage and limitations

Audited: every crate under `crates/`, workspace manifests, `deny.toml`, SQL safety, driver error and TLS handling, CLI secret handling, and the proc macros.

Not run: MSRV check, because the 1.90 toolchain is not installed. Neon, because `just test-neon` needs a local Neon env file and is by hand only. Race detector, because it is not available on this machine.

`schema:generate --output /tmp/kiseri-outside-schema.rs` wrote a new generated file outside the project. `--output` is the path the user typed, and an existing non-generated file is refused, so this is recorded as checked behavior rather than a finding.

## Change log

- 2026-12-29T03:02:26+07:00: status draft (audit started)
- 2026-12-29T03:09:25+07:00: partial baseline recorded
- 2026-12-29T03:16:46+07:00: findings F-01 to F-09 recorded; server suites still running
- 2026-12-29T03:29:19+07:00: status draft -> in_review; F-10 added; server suites, Turso sync, and cargo hack recorded
- 2026-12-29T03:36:43+07:00: status in_review -> approved; owner approved plan-00024 and D6
