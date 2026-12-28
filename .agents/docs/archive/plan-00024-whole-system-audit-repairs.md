---
status: done
created: 2026-12-29T03:29:19+07:00
updated: 2026-12-29T04:27:12+07:00
phases:
    - id: 1
      title: Refuse a second statement on the MySQL text protocol
      status: committed (e0e2af2)
      note: text-protocol compiled SQL that is not exactly one allowed control statement is refused before `query_drop`; `just test-mysql` and `just test-mariadb` passed
    - id: 2
      title: Keep URL parameter values out of MySQL and CLI errors
      status: committed (dc048e1)
      note: MySQL URL parse errors name the parameter and omit the value; the CLI `sslmode` error names the allowed modes and omits the rejected value; `cargo nextest run -p kiseri-mysql -p kiseri-cli` passed; live CLI stderr for `require_ssl=SECRETPW`, `verify_identity=SECRETPW`, and `sslmode=SECRETPW` did not contain the marker
    - id: 3
      title: Write DDL values as immediates
      status: committed (8424391)
      note: `check`, `generated_always_as`, `add_check_constraint`, `modify_front`, and `modify_end` write values into the SQL and refuse a list; `cargo nextest run -p kiseri --test ddl_compiler --test schema` and `just test-sqlite` passed
    - id: 4
      title: Mask a password after `#` and guard migration rollback
      status: committed (1d283c2)
      note: `mask_query` splits on `&` and `#` and hides a `password=` value after a fragment; `migration:rollback` takes `--force` and `guard::confirm`; `cargo nextest run -p kiseri-cli` passed; live rollback against `0.0.0.0` asked for `--force` without `--force` and connected with it; live CLI stderr for `#password=SECRETPW` did not contain the marker
    - id: 5
      title: Confine migrations! and seeds! folders
      status: committed (4b46160)
      note: `migrations!` and `seeds!` refuse a folder that leaves the crate after normalization and refuse a symlink folder or file; `read_sql_dir` refuses a symlink; the CLI refuses a `migrations.dir` or `seeds.dir` that leaves the project; `cargo nextest run -p kiseri-macros -p kiseri --lib -p kiseri-cli` and `-p kiseri-sqlite --test migrations_macro --test seeds_macro` passed; the `../outside` compile_fail doctest passed
    - id: 6
      title: Hygiene, JSON array locations, and stale records
      status: committed (2e1e83d)
      note: the two `expect` calls carry `INVARIANT` comments; the compiler accepts an `ArrayLocation` only as an integer or `#-` plus digits (`Error::InvalidJsonArrayLocation`); `sql_injection.rs` and `rust.md` match the tree; `cargo nextest run -p kiseri --test json_traversal --test sql_injection` and `just format-check` passed
    - id: 7
      title: Docs sync, ledger close, handover
      status: committed (24a1843)
      note: K138, K139, D31, D32, `rust.md`, and the human docs in both languages match the landed repairs; issue-00015 archived; `just format-check` and `docsite/scripts/check-locales.mjs` passed
    - id: 8
      title: Final validation
      status: done
      note: unit nextest of the five named crates passed 1262; `just test-sqlite`, `just test-mysql`, and `just test-mariadb` passed, including the text-protocol second-statement cases that keep the table; clippy `-D warnings` passed; `just verify` passed (2103 nextest, 1142 skipped); `cargo hack check --workspace --each-feature` passed 94 of 94; live CLI stderr omitted `SECRETPW` for `require_ssl`, `verify_identity`, `sslmode`, and `#password=`; remote rollback asked for `--force` and connected with it; DDL snapshots keep an empty parameter list; K138 and K139 match the code
---

# Repair the whole-system audit findings — close F-01 to F-10 without touching the known ledger items

## Objective

The whole-system audit on `f8437d5` (`audit-00001-whole-system`) found three medium defects, five low findings, and two info items. After this plan, MySQL and MariaDB refuse a second statement on the text protocol, URL and `sslmode` errors omit the rejected value, DDL compile with an empty parameter list, and the low findings are closed or recorded. The plan does not reopen issue-00002, issue-00009, issue-00011, issue-00012, or issue-00014, and it does not change the two `deny.toml` ignores.

## Current state (verified in the tree, 2026-12-29)

- **MySQL text protocol runs a second statement** — `crates/kiseri-mysql/src/driver.rs:194` sends a parameterless control statement through `query_drop` (`:387`, `:487`). `needs_text_protocol` (`:217`) matches only the first word. Live probe: `sql::raw("rollback; drop table ...")` returned `Ok` and the table was gone on MySQL 8.4 and MariaDB 11.4; `select 1; drop table ...` failed and the table remained. Profiles set `rejects_second_statement: true` (`conformance.rs:63`, `conformance_mariadb.rs:65`). The conformance case uses `create view ...; drop table spell` (`cases.rs:1278`), which takes the binary path. K138 and `mysql.md:315` say a built query rejects a second statement.
- **MySQL URL parse error prints the value** — `map_error` (`crates/kiseri-mysql/src/error.rs:185`) wraps `mysql_async` 0.37.1 `Invalid value `{value}' for connection URL parameter `{param}'` (`error/mod.rs:89`) as `Error::Driver`. Live CLI: `require_ssl=SECRETPW`, `verify_identity=SECRETPW`, and `mariadb://...require_ssl=SECRETPW` printed the marker. K139 says the connection string never appears in an error. The test `a_mysql_or_mariadb_url_fails_at_connect_and_never_shows_its_password` covers a userinfo password on a refused port.
- **CLI `sslmode` error prints the value** — `crates/kiseri-cli/src/tls.rs:92` writes `sslmode {other:?}`. Live CLI: `sslmode=SECRETPW` printed the marker. `allow_and_unknown_values_are_refused_without_the_url` (`tls.rs:298`) hides the userinfo password, not the `sslmode` value. Postgres `connect_timeout`, MSSQL `encrypt`, and ClickHouse unknown parameters did not echo the marker.
- **Several DDL builders bind parameters** — `check` (`column_definition_builder.rs:177`), `generated_always_as` (`:188`), `add_check_constraint` (`create_table_builder.rs:179`), `modify_front` (`:224`), and `modify_end` (`:234`) reach the ordinary value printer (`default_query_compiler.rs:2175`). `default_to` and partial-index `and_where` already rewrite immediates (`create_index_builder.rs:56`). `rust.md` line 31 and `tables.md:72` say a schema statement binds no parameters. SQLite rejects `check (?)`.
- **`mask_url` misses `#password=`** — `mask_query` (`url.rs:560`) splits only on `&`. `mask_token` (`:542`) already treats `#` as a delimiter. The test `masking_hides_a_password_that_holds_url_delimiters` covers `#&password=`, not `#password=`.
- **`migrations!` and `seeds!` follow `..` and symlinks** — `migrations.rs:42` joins `CARGO_MANIFEST_DIR` with the caller folder; `:115` keeps `is_file()` entries. `read_sql_dir` (`source.rs:36`) uses the same `is_file()` follow.
- **`migration:rollback` is unguarded** — `migration/mod.rs:66` has no `guard::confirm` and clap has no `--force` (`cli.rs:161`). `migration:reset` confirms (`:95`). D31 records that rollback is not guarded.
- **Two production `expect` calls lack `INVARIANT`** — `kiseri-libsql/src/driver.rs:635` and `alter_table_builder.rs:533`. Postgres, MySQL, and SQL Server `Held` derefs already carry the comment.
- **Stale records** — `sql_injection.rs:1` still skips JSON-path cases; `json_traversal.rs` already covers hostile keys. `rust.md:45` cites `migrator.rs:685`; the call is at `:722`. Production `AssertSqlSafe` is not only that site.
- **Public JSON array location** — `JsonPathLegNode.value` is a public `String` (`json_path_leg_node.rs:11`). The compiler writes it through `sanitize_string_literal` (`default_query_compiler.rs:2125`). A hand-built `0]' or '1'='1` stayed inside the quoted path; quotes were doubled.

## Decisions

- **D1 (2026-12-29): refuse any text-protocol SQL that is not exactly one allowed control statement, after the `release` rewrite.** Transaction control stays on the text protocol because MySQL refuses to prepare those statements (error 1295, K138). The cost: a caller who today sends `rollback; ...` as raw SQL will get an error instead of a silent second statement. Rejected: turn off `CLIENT_MULTI_STATEMENTS` — `mysql_async` 0.37.1 sets it in `opts/mod.rs:1158` and the driver does not own that flag. Rejected: move control statements to the binary protocol — MySQL answers 1295.
- **D2 (2026-12-29): MySQL URL parse errors name the parameter and omit the value; the CLI `sslmode` error names the allowed modes and omits the rejected value.** The cost: a debug session no longer sees the bad value in the error text. Rejected: print the value only when it is not secret-shaped — the driver cannot know which query values are secrets.
- **D3 (2026-12-29): rewrite values in `check`, `generated_always_as`, `add_check_constraint`, `modify_front`, and `modify_end` to immediates, and refuse a list of values with `Error::InvalidImmediateValue`.** Same rule `default_to` and partial-index `and_where` already use. The cost: a list of values in those clauses becomes a compile error. Rejected: leave `?` in DDL — SQLite refuses bound parameters in `CHECK`, and the docs already say the parameter list is empty.
- **D4 (2026-12-29): `mask_query` splits on `&` and `#`, matching `mask_token`.** The cost: a `#` inside a query value is treated as a delimiter for masking only; the driver still reads the URL as before. Rejected: leave the comment that `#` is not a delimiter — the `#password=` case stays visible.
- **D5 (2026-12-29): `migrations!` and `seeds!` refuse a folder that leaves the crate root after normalization, and refuse a symlink.** Runtime `read_sql_dir` refuses a symlink and a path that leaves the project root the CLI already resolved. The cost: a crate that today embeds `migrations!("../shared")` or a symlinked folder must move the files. Rejected: keep following symlinks — a mistaken path can embed files the author did not mean to ship.
- **D6 (2026-12-29): `migration:rollback` takes `--force` and `guard::confirm`, amending D31.** The owner approved this pick on 2026-12-29. Rollback is destructive and the other destructive commands already confirm. The cost: a remote rollback without `--force` now asks for the database name, and D31's sentence that rollback is not guarded must change. Rejected: leave D31 as written — a remote `migration:rollback` still runs with no prompt.
- **D7 (2026-12-29): the compiler accepts an `ArrayLocation` only as an integer or `#-` plus digits.** The builder already writes that form. The cost: a hand-built node with other text becomes a compile error. Rejected: leave the sanitizer as the only check — the path meaning can change even though quotes are doubled.
- **D8 (2026-12-29): add the missing `INVARIANT` comments; do not replace the two `expect` calls.** Both look like true invariants, and no panic was reproduced. Rejected: turn them into errors — that would change a stream and a builder path with no evidence the invariant fails.

## Shape and enforcement points

| What | Where | The record |
| --- | --- | --- |
| Text protocol stays one statement | `architecture.md` K138; `docsite/docs/0.x/en/guide/drivers/official/mysql.md` | A second statement on the text path is refused |
| URL errors omit values | `architecture.md` K139; CLI error rustdoc | A query-parameter value never appears in an error |
| DDL binds no parameters | `rust.md` line 31; `docsite/docs/0.x/en/guide/schema/tables.md` | `check`, generated expressions, and table modifiers write immediates |
| Rollback confirmation | `architecture.md` D31; CLI migration guide | Rollback confirms unless the database is local (D6, owner, 2026-12-29) |
| Closed findings | `archive/issue-00015` | The owner's picks, the date, this plan |

## Execution rules

- **Atomic commit per phase**, each with the message its heading names, pushed to the plan's draft pull request; the owner's go-ahead names the phases it covers and authorizes their commits and pushes.
- **The owner approved the plan on 2026-12-29 and named phase 1.** Phase 1's commit and push to the draft pull request are authorized. Later phases wait for a go-ahead that names them. The closing ledger commit rides the last phase; merging the pull request waits for the owner's review.
- **Phase 1 runs in a new session**, as the owner asked on 2026-12-29.
- **The owner's parallel work is untouchable:** none named for this session.
- **Per-phase validation runs before each phase's commit:** the tests of what the phase changed. The full gate runs once, in the final validation.
- **E2E** is recorded n/a: the repairs are library, driver, and CLI behavior covered by the crate suites and a live CLI run.
- **Docs and agent files only** in this writing turn: `just format-check`.

## Phases

1. **Refuse a second statement on the MySQL text protocol** — before `query_drop`, refuse text that is not exactly one allowed control statement after the `release` rewrite. Agent: `engineer`. Records: K138. Validation: `just test-mysql` and `just test-mariadb`; a driver test that `rollback; drop table ...` fails and the table remains. _Commit: `fix(mysql): refuse a second statement on the text protocol`._
2. **Keep URL parameter values out of MySQL and CLI errors** — map a MySQL URL parse error without the value; omit the rejected `sslmode` value. Agent: `executor`. Records: K139. Validation: `cargo nextest run -p kiseri-mysql -p kiseri-cli`; live `kiseri --database-url` with `require_ssl=SECRETPW`, `verify_identity=SECRETPW`, and `sslmode=SECRETPW` against scratch URLs; stderr must not contain the marker. _Commit: `fix(cli): omit URL parameter values from errors`._
3. **Write DDL values as immediates** — rewrite values in the five builders named in D3; snapshot tests assert an empty parameter list. Agent: `engineer`. Records: `rust.md` DDL contract. Validation: `cargo nextest run -p kiseri --test ddl_compiler --test schema`; `just test-sqlite`. _Commit: `fix(core): write DDL values as immediates`._
4. **Mask a password after `#` and guard migration rollback** — split `mask_query` on `&` and `#`; add `--force` and `guard::confirm` to `migration:rollback` (D6). Agent: `executor`. Records: D31. Validation: `cargo nextest run -p kiseri-cli`; live rollback against a scratch remote-style URL. _Commit: `fix(cli): mask a fragment password and confirm rollback`._
5. **Confine `migrations!` and `seeds!` folders** — refuse a path that leaves the crate root and refuse a symlink; apply the same rule to `read_sql_dir`. Agent: `executor`. Records: none beyond this plan. Validation: `cargo nextest run -p kiseri-macros -p kiseri --test migrations_macro`; a compile-fail or unit test for `../outside` and a symlink. _Commit: `fix(macros): keep migration folders inside the crate`._
6. **Hygiene, JSON array locations, and stale records** — add the two `INVARIANT` comments; reject a non-integer `ArrayLocation`; update `sql_injection.rs` and `rust.md`. Agent: `executor`. Records: `rust.md`. Validation: `cargo nextest run -p kiseri --test json_traversal --test sql_injection`; `just format-check`. _Commit: `chore(core): close the audit hygiene and stale records`._
7. **Docs sync, ledger close, handover** — K138, K139, D31, `rust.md`, the MySQL driver page, the schema tables page, the CLI migration page, both languages; issue-00015 flips and archives; index rows move; handover written. Agent: `executor`. Validation: docs claims diff-checked against the landed code; `just format-check`; `docsite/scripts/check-locales.mjs`. _Commit: `docs: record the whole-system audit repairs`._
8. **Final validation** — the matrix below. Agent: `tester`. Validation: the matrix green end to end. _Commit: none if green; the ledger note rides the docs phase._

## Test matrix

| What | How | Green |
| --- | --- | --- |
| Unit | `cargo nextest run -p kiseri -p kiseri-mysql -p kiseri-cli -p kiseri-macros -p kiseri-libsql` | New behavior and its failure paths |
| Integration | `just test-sqlite`, `just test-mysql`, `just test-mariadb` | Second statement refused; DDL runs; tables remain |
| Lint | `cargo clippy --workspace --all-targets --all-features -- -D warnings` | 0 warnings |
| Full suite | `just verify` and `cargo hack check --workspace --each-feature` | All green |
| CLI | Live `kiseri` against scratch URLs under `/tmp` for the error-text and rollback cases | Marker absent; remote rollback asks unless `--force` |
| E2E | n/a: crate suites and the live CLI run cover the repairs | — |
| Contract drift | SQL snapshots for the DDL immediates; K138 and K139 rows match the code | Snapshots and records agree |

## Explicitly out of scope

- **issue-00002, issue-00009, issue-00011, issue-00012, issue-00014** — already in the ledger; this tree did not change them.
- **`deny.toml` ignores for `h2` 0.3.27 and `chrono` 0.4.46** — they unlock when `libsql` moves to `hyper` 1 and when `duckdb` / `arrow` drop the unmaintained `chrono`.
- **MSRV install and Neon** — the audit recorded both as not run; this plan does not install a toolchain or open a Neon env file.
- **`schema:generate --output` outside the project** — checked behavior: the user typed the path, and a non-generated file is refused.
