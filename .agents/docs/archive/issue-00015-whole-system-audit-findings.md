---
status: resolved
created: 2026-12-29T03:29:19+07:00
updated: 2026-12-29T04:14:57+07:00
summary: "The whole-system audit on f8437d5 found ten items: MySQL text-protocol second statements, URL and sslmode values in errors, DDL bound parameters, mask_url, macro folder paths, rollback confirmation, two expect comments, stale records, and JSON array locations. All ten are resolved in plan-00024. Known ledger issues are not re-filed."
count: 10
---

# Findings of the whole-system audit

Found by `audit-00001-whole-system` on `f8437d5`. Plan: `plan-00024-whole-system-audit-repairs`. Known items issue-00002, issue-00009, issue-00011, issue-00012, and issue-00014 stay in their own files. All ten items are resolved; this file archives with phase 7 of that plan. Live content stays in the plan and in `architecture.md`.

## MySQL and MariaDB text protocol runs a second statement

- status: resolved (2026-12-29; plan-00024 phase 1, `e0e2af2`)
  area: kiseri-mysql/driver
  summary: A parameterless statement whose first word is a control keyword goes through `query_drop` (`crates/kiseri-mysql/src/driver.rs:194`, `:387`). `mysql_async` 0.37.1 sets `CLIENT_MULTI_STATEMENTS`. Live probe 2026-12-29: `sql::raw("rollback; drop table ...")` returned `Ok` and the table was gone on MySQL 8.4 and MariaDB 11.4; the binary path kept the table. Profiles set `rejects_second_statement: true`.
  resolution: `Job::compiled` refuses text-protocol SQL that is not exactly one allowed control statement after the `release` rewrite (`crates/kiseri-mysql/src/driver.rs:203`, `one_control_statement` at `:235`). The error is `Error::Driver` with `InvalidInput` (`crates/kiseri-mysql/src/error.rs:180`). Unit tests cover allowed control statements, stacked texts, quotes and comments, and the rewrite. Driver tests `a_second_statement_on_the_text_protocol_is_refused_and_the_table_remains` (`crates/kiseri-mysql/tests/driver.rs:323`, `tests/mariadb.rs:215`) keep the table. `just test-mysql` and `just test-mariadb` passed on 2026-12-29.
  plan: plan-00024 phase 1
  trigger: None — closed.
  note: F-01, medium, verified.

## MySQL URL parse error prints a query-parameter value

- status: resolved (2026-12-29; plan-00024 phase 2, `dc048e1`)
  area: kiseri-mysql/error
  summary: `map_error` (`crates/kiseri-mysql/src/error.rs:185`) wraps `mysql_async` `Invalid value `{value}' for connection URL parameter `{param}'`. Live CLI 2026-12-29: `require_ssl`, `verify_identity`, and a `mariadb://` URL printed the probe marker. K139 says the connection string never appears in an error.
  resolution: `map_error` (`crates/kiseri-mysql/src/error.rs:193`) maps `InvalidParamValue` to `Error::Driver` that names the parameter and omits the value. `MysqlDriverBuilder::build` (`crates/kiseri-mysql/src/builder.rs:115`) uses `map_error`, so a parse error never wraps the `mysql_async` text. Tests: `a_bad_url_parameter_names_the_parameter_and_omits_the_value` in `error.rs` and `builder.rs`; CLI `a_mysql_url_parameter_error_never_shows_the_value`. Live CLI 2026-12-29: `require_ssl=SECRETPW`, `verify_identity=SECRETPW`, and a `mariadb://` URL printed the parameter name and not the marker.
  plan: plan-00024 phase 2
  trigger: None — closed.
  note: F-02, medium, verified.

## Several DDL builders bind parameters

- status: resolved (2026-12-29; plan-00024 phase 3, `8424391`)
  area: kiseri/schema
  summary: `check`, `generated_always_as`, `add_check_constraint`, `modify_front`, and `modify_end` pass values through the ordinary printer (`default_query_compiler.rs:2175`). Compile probe: `check (?)` with the value in `parameters`. SQLite rejects `check (?)`. `rust.md` line 31 and `tables.md:72` say a schema statement binds no parameters.
  resolution: `schema::immediate` (`crates/kiseri/src/schema/mod.rs:59`) rewrites values to immediates and refuses a list with `Error::InvalidImmediateValue`. The five builders, the column modifiers of the same names, and `alter table` `add_check_constraint` call it. `ddl_values_are_written_into_the_sql` asserts an empty parameter list. `cargo nextest run -p kiseri --test ddl_compiler --test schema` and `just test-sqlite` passed on 2026-12-29.
  plan: plan-00024 phase 3
  trigger: None — closed.
  note: F-03, medium, verified.

## `mask_url` leaves `password=` after `#` when no `&` follows

- status: resolved (2026-12-29; plan-00024 phase 4, `1d283c2`)
  area: kiseri-cli/url
  summary: `mask_query` (`crates/kiseri-cli/src/url.rs:560`) splits only on `&`. A replica of `postgres://h/db?x=1#password=SECRETPW` left the marker visible. `mask_token` already treats `#` as a delimiter.
  resolution: `mask_query` (`crates/kiseri-cli/src/url.rs:560`) starts at the first `?` or `#` and splits pairs on `&` and `#`. `masking_hides_a_password_that_holds_url_delimiters` covers `?x=1#password=` and `#password=` with no query. Live CLI 2026-12-29: an unsupported URL with `#password=SECRETPW` printed `password=***` and not the marker.
  plan: plan-00024 phase 4
  trigger: None — closed.
  note: F-04, low, verified.

## `migrations!` and `seeds!` follow `..`, absolute paths, and symlinks

- status: resolved (2026-12-29; plan-00024 phase 5, `4b46160`)
  area: kiseri-macros/migrations
  summary: `migrations.rs:42` joins `CARGO_MANIFEST_DIR` with the caller folder; `:115` keeps `is_file()` entries, which follow a symlink. Runtime `read_sql_dir` (`source.rs:36`) does the same.
  resolution: `confined_crate_dir` (`crates/kiseri-macros/src/migrations.rs:45`) refuses a folder that leaves the crate after normalization and a symlink; `seeds!` uses the same check. `read_sql_dir` (`crates/kiseri/src/migration/source.rs:27`) refuses a symlink folder or file with `MigrationError::Symlink`. The CLI `confine_to_project` (`crates/kiseri-cli/src/context.rs:415`) refuses a `migrations.dir` or `seeds.dir` that leaves the project. Tests cover `../outside`, a symlink folder, and a symlink file.
  plan: plan-00024 phase 5
  trigger: None — closed.
  note: F-05, low, verified by reading; no live embed of an outside file.

## `migration:rollback` has no remote confirmation

- status: resolved (2026-12-29; plan-00024 phase 4, `1d283c2`)
  area: kiseri-cli/migration
  summary: `migration/mod.rs:66` has no `guard::confirm` and clap has no `--force` (`cli.rs:161`). `migration:reset` confirms (`:95`). D31 currently records that rollback is not guarded. On 2026-12-29 the owner picked D6: confirm like reset and amend D31.
  resolution: `MigrationCommand::Rollback` takes `--force` (`crates/kiseri-cli/src/cli.rs:174`) and calls `guard::confirm` after the pooler refusal (`crates/kiseri-cli/src/migration/mod.rs:73`). Tests: `rollback_asks_a_remote_database_for_confirmation_and_stops_without_a_terminal` and the rollback half of `force_passes_the_guard_and_the_command_goes_on_to_connect`. Live CLI 2026-12-29: rollback against `0.0.0.0` refused without `--force` and went on to connect with it; the password marker was absent. D31 now lists rollback among the guarded commands.
  plan: plan-00024 phase 4
  trigger: None — closed.
  note: F-06, low, verified. D6 approved 2026-12-29.

## Two production `expect` calls have no `INVARIANT` comment

- status: resolved (2026-12-29; plan-00024 phase 6, `2e1e83d`)
  area: kiseri-libsql/driver
  summary: `crates/kiseri-libsql/src/driver.rs:635` and `crates/kiseri/src/schema/alter_table_builder.rs:533` call `expect` without `// INVARIANT:`. The Postgres, MySQL, and SQL Server `Held` derefs already carry that comment.
  resolution: both `expect` calls keep their panic and now carry `// INVARIANT:` (`crates/kiseri-libsql/src/driver.rs:635`, `crates/kiseri/src/schema/alter_table_builder.rs:534`).
  plan: plan-00024 phase 6
  trigger: None — closed.
  note: F-07, low, verified.

## Skip list and `rust.md` line numbers are stale

- status: resolved (2026-12-29; plan-00024 phase 6, `2e1e83d`)
  area: kiseri/tests
  summary: `sql_injection.rs:1` still skips JSON-path cases; `json_traversal.rs` already covers hostile keys. `rust.md:45` cites `migrator.rs:685`; the call is at `:722`. Production `AssertSqlSafe` is not only that site.
  resolution: `sql_injection.rs` names `json_traversal.rs` (`a_member_is_escaped_not_written`) as the cover for the six JSON-path cases. `rust.md` cites `migrator.rs:722` and lists the other production `AssertSqlSafe` sites.
  plan: plan-00024 phase 6
  trigger: None — closed.
  note: F-08, info, verified.

## Public JSON array location is not checked as an integer

- status: resolved (2026-12-29; plan-00024 phase 6, `2e1e83d`)
  area: kiseri/compiler
  summary: `JsonPathLegNode.value` is a public `String` (`json_path_leg_node.rs:11`). The compiler writes an `ArrayLocation` through `sanitize_string_literal` (`default_query_compiler.rs:2125`). A hand-built `0]' or '1'='1` stayed inside the quoted path.
  resolution: `json_reference` (`crates/kiseri/src/query_compiler/default_query_compiler.rs:2126`) accepts an `ArrayLocation` only as an integer or `#-` plus digits; any other text is `Error::InvalidJsonArrayLocation`. `a_hand_built_array_location_must_be_an_integer_or_from_end` covers `0`, `-1`, `#-1`, and the hostile text.
  plan: plan-00024 phase 6
  trigger: None — closed.
  note: F-09, info, verified.

## CLI `sslmode` error prints the unsupported value

- status: resolved (2026-12-29; plan-00024 phase 2, `dc048e1`)
  area: kiseri-cli/tls
  summary: `tls.rs:92` writes `sslmode {other:?}`. Live CLI 2026-12-29: `sslmode=SECRETPW` printed the marker. The test at `tls.rs:298` hides the userinfo password, not the `sslmode` value.
  resolution: the refused `sslmode` message (`crates/kiseri-cli/src/tls.rs:91`) names the allowed modes and omits the rejected value. `allow_and_unknown_values_are_refused_without_the_url` covers `sslmode=SECRETPW`. Live CLI 2026-12-29: `sslmode=SECRETPW` printed the allowed modes and not the marker.
  plan: plan-00024 phase 2
  trigger: None — closed.
  note: F-10, low, verified.
