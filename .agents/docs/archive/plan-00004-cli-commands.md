---
status: done
created: 2026-12-14T00:51:31+07:00
updated: 2026-12-14T13:44:58+07:00
phases:
    - id: 1
      title: CLI library, config discovery, and driver dispatch
      status: done
      note: "f846e3b, committed 2026-12-14 as feat(cli): parse commands and resolve kiseri.toml, .env, and the database URL; 48 unit tests; seed:create has no --rust flag (Q2)"
    - id: 2
      title: Migration commands
      status: done
      note: "43828bc, committed 2026-12-14 as feat(cli): run, roll back, reset, and inspect migrations; 23 SQLite and 4 Postgres CLI tests; migration:fresh and --seed stay not implemented; Postgres tests create their scratch database through the driver until database:create lands"
    - id: 3
      title: Rust migrations through the user's binary
      status: done
      note: "8089258, committed 2026-12-14 as feat(cli): delegate Rust migrations to the user's binary; the test runner is the example crates/kiseri-cli/examples/migrate.rs (no new crate); a runner that starts kiseri again is refused through KISERI_RUNNER_ACTIVE"
    - id: 4
      title: Database group and migration:fresh
      status: done
      note: "ffd8839, committed 2026-12-14 as feat(cli): create, drop, and reset databases, and add migration:fresh; --seed on fresh stays not implemented; Postgres tests now create and drop their databases through database:create and database:drop"
    - id: 5
      title: Seeds
      status: done
      note: "678eeec, committed 2026-12-14 as feat(cli): create and run seeds; SQL only (Q2); adds kiseri::migration::split_statements (owner picked option 1); each seed in its own transaction, name order, all read and split before the first runs; --seed on run and fresh; CliError::NotImplemented removed"
    - id: 6
      title: The sql command
      status: done
      note: "f06ce8b and 4af489a, committed 2026-12-14 as feat(cli): run one-off queries with kiseri sql; text table or --json (serde_json writes each value, objects joined by hand to keep column order); a blob is \\x hex; the CLI turns on the json, uuid, and jiff value types (follow-up commit feat(cli): decode dates, uuids, and json in kiseri sql); no row count in JSON, it goes to stderr; landed before phase 5, which waits on how seeds reach the core SQL splitter"
    - id: 7
      title: Docsite sync
      status: done
      note: "03397d2, committed 2026-12-14 as docs: document the kiseri CLI; guide/cli.md is new and every shell snippet ran against SQLite files under /tmp and the Rust snippets in a scratch crate; the guide's trust-model and no-TLS notes come from the security review; `MigrationError::LockTimeout` does not exist in the tree (the Postgres lock timeout is an Error::Driver), so the changelog names only split_statements"
    - id: 8
      title: Agent docs sync, ledger close, handover
      status: done
      note: "committed 2026-12-14 as docs: record the CLI as built and close plan-00004; D12, D33, D61 refined to the tree, roadmap Phase 3 landed with RI-6 (Rust seeds) and RI-7 (Windows runner) parked, handover-00004 written (partial until phase 9), handover-00003 archived; the plan stays here until phase 9 passes"
    - id: 9
      title: Final validation
      status: done
      note: "2026-12-14, matrix green at f18eac3: just verify (702 tests, 49 doctests), just test-sqlite (122), just test-pg three runs (247 each), just hack (286 runs), just deny, just docsite-build, rumdl, cargo package --workspace (7 crates); live SQLite and Postgres runs match guide/cli.md, no scratch databases left. security-review findings fixed in b2441cd (guard follows tokio-postgres host, hostaddr, and @ parsing and fails closed; mask_url; control characters escaped in sql output; TOML errors carry no values; SQLite drop checks the header; the runner command is printed and split before ${VAR} expansion); review mismatches fixed in 7cc5ef9 (rollback --to refuses a pending target) and f18eac3 (command doc comments no longer reach an embedder's help); 1468a1a prints nothing to drop for a missing Postgres database. Branch synced with main in merge 5352d1a (MigrationError::LockTimeout, 780fbed). The owner kept the remote guard to D31's commands.""
---

# Ship the `kiseri` CLI: config, migration, seed, database, and sql commands

## Objective

Roadmap Phase 3 turns the `kiseri-cli` scaffold, which only prints its version, into the command set of `architecture.md` D12, configured by `kiseri.toml` and the environment (D30, D32), guarded on destructive commands (D31), and usable as a library that a user's own clap CLI embeds (D33). Every command runs through the core `Migrator` and drivers that plan-00003 and plan-00002 landed; the CLI adds parsing, config, output, and the guard, never its own migration logic. Turso and libSQL stay out: their crates are empty scaffolds.

## Current state (verified in the tree, 2026-12-14)

- **The CLI is a stub.** `crates/kiseri-cli/src/main.rs:1-20` handles `-V`/`--version` and nothing else; `crates/kiseri-cli/Cargo.toml` has no dependencies and no `[lib]` target. Its README says "early scaffold".
- **The core carries every migration operation.** `Migrator` (`crates/kiseri/src/migration/migrator.rs:69-242`): `new`, `table`, `allow_unordered`, `ignore_checksum`, the three hooks, `migrate_to_latest`, `migrate_up`, `migrate_down(n)`, `migrate_to(name)`, `rollback_batch`, `reset`, `status`. `read_sql_dir` (`migration/source.rs:27`) reads `.sql` files and fails on an `.rs` file. `Migration::sql`/`Migration::rust` (`migration/migration.rs:100,152`).
- **Drivers open from a URL or a path.** `PostgresDriver::connect(url)` (`crates/kiseri-postgres/src/driver.rs:104`, no TLS), `SqliteDriver::open(path)` and `in_memory()` (`crates/kiseri-sqlite/src/driver.rs:74,81`). `crates/kiseri-turso/src/lib.rs` "exposes no API yet".
- **The introspector lists tables.** `QueryCreator::introspection().get_tables()` (`crates/kiseri/src/introspection/mod.rs:133`), used here by `migration:fresh`.
- **Approved dependencies for the CLI** (`rules.md`, "Dependencies"): `clap` (derive), `clap_complete`, `toml`, `serde`, and `tokio`; `.env` is read by kiseri's own parser. None is declared in `[workspace.dependencies]` yet (`Cargo.toml:25-41`).
- **Decisions this plan builds:** D8 (SQL and Rust migrations, the runner), D10 (clap, completions), D11 (file names, `migration:fix`), D12 (command list), D24 (table), D25 (rollback forms), D27 (unordered), D28 (checksums, `--ignore-checksum`), D29 (seeds), D30 (config), D31 (guard), D32 (monorepos), D33 (library). K33 records the CLI difference from kysely-ctl.
- **Tests:** `just test-sqlite` runs `-p kiseri-sqlite -p kiseri-turso`, `just test-pg` runs `-p kiseri-postgres` (`justfile:133-140`); neither covers `kiseri-cli` yet. CI runs `cargo nextest run --workspace --all-features` and the Postgres job runs `cargo test -p kiseri-postgres` (`.github/workflows/ci-rust.yml:123,168`).

## Decisions

- **P1 (2026-12-14): `kiseri-cli` gains a `[lib]` (`kiseri_cli`) beside the `kiseri` binary, whose `main` is `kiseri_cli::main()`.** The library exports `Cli` (the top-level parser with the global flags), `Command`, `MigrationCommand`, `SeedCommand`, `DatabaseCommand`, `Context`, `execute(&Command, &Context)`, `run(Vec<Migration>)`, and `CliError`. Subcommand names are the colon forms of D12 (`#[command(name = "migration:run")]`), so a user flattens `MigrationCommand` into their own clap enum. Rejected: a binary-only crate (breaks D33).
- **P2 (2026-12-14): config resolution.** Global flags `-c, --config <file>`, `-C <dir>`, `--database-url <url>`. `kiseri.toml` is the nearest one walking up from the working directory (or `-C`); every relative path in it resolves against its own directory (D32). The URL is the first of: `--database-url`; `database_url` in `kiseri.toml` (after `${VAR}` expansion); `DATABASE_URL` in the process environment; `DATABASE_URL` in the `.env` beside the config (or in the working directory when no config exists). The process environment wins over `.env`, as every dotenv loader does. An unknown key in `kiseri.toml` is an error (`#[serde(deny_unknown_fields)]`), so a typo never silently falls back to a default. `${VAR}` reads the process environment, then `.env`; an unset variable is an error naming it.
- **P3 (2026-12-14): the `.env` parser.** `KEY=VALUE` per line, optional `export` prefix, `#` comments on their own line, values optionally in single quotes (literal) or double quotes (`\n`, `\"`, `\\` escapes); no interpolation and no multi-line values. A malformed line is an error with its line number. It never prints a value, so a secret cannot reach the terminal through an error.
- **P4 (2026-12-14): the driver comes from the URL scheme.** `postgres://` and `postgresql://` open `PostgresDriver::connect`; `sqlite:<path>`, `sqlite://<path>`, and `sqlite::memory:` open `SqliteDriver`, a relative path resolving against the config directory. Anything else is an error listing the supported schemes. An error message shows the URL with its password replaced by `***`.
- **P5 (2026-12-14): output and exit codes.** Progress and results go to stdout, one line per migration (`migrated  000001_create_wizard_table  (12 ms)`), through the `Migrator` hooks; errors go to stderr as `error: <message>` with the error's source chain. Exit codes: 0 success, 1 a command failed, 2 a usage error (clap's own). No colour in this plan.
- **P6 (2026-12-14): `migration:create` templates.** The name must be snake case (`[a-z0-9_]+`). `create_<table>_table` writes a create-table template, `add_<x>_to_<table>` and `<x>_to_<table>` an alter-table template, anything else an empty one; SQL files carry the `-- +kiseri Up`/`Down` markers, `--rust` files the `up`/`down` functions of `migrations!`. The version follows D11 (`[migrations] naming` or `--timestamp`). The command refuses to overwrite a file.
- **P7 (2026-12-14): Rust migrations run through the runner.** When the migrations folder holds an `.rs` file, every `migration:` command that touches the database execs `[migrations] runner` (split shell-style, no shell) with the same arguments and the config directory as the working directory, and exits with its code; without a `runner` it fails, naming the key. `migration:create` and `migration:fix` never delegate. The user's binary calls `kiseri_cli::run(kiseri::migrations!("migrations"))`, which parses the same `Cli`, uses the embedded migrations instead of reading the folder, and never delegates.
- **P8 (2026-12-14): the guard (D31).** A database counts as local for a SQLite file, `sqlite::memory:`, a Unix socket, and the hosts `localhost`, `127.0.0.1`, and `::1`. Otherwise the command prints the host and database and reads the database name from stdin; a non-terminal stdin (`std::io::IsTerminal`) without `--force` fails before connecting.
- **P9 (2026-12-14): `database:` commands.** Postgres connects to the `postgres` maintenance database on the same server and runs `create database` / `drop database if exists` with the name quoted as an identifier (`sqlx`'s approach, `research/sqlx.md`); SQLite creates or deletes the file (and its `-wal`, `-shm` files). `database:reset` is drop, create, `migration:run`. `database:drop` refuses `sqlite::memory:`.
- **P10 (2026-12-14): `migration:fix`** renumbers every timestamp-versioned file after the highest sequential version, in timestamp order, keeping the rest of the name, as goose's `fix` does; it touches only files, and prints each rename. Checksums cover the file text, not its name, so a renamed applied migration keeps matching, but its row names the old file: the command warns when a renamed file is in the migration table.
- **P11 (2026-12-14): seeds run with the `Migrator`'s SQL parser and one transaction each (D29).** A seed file has no markers: the whole file is the up section, split into statements by the same parser (so `-- +kiseri StatementBegin`/`StatementEnd` work for a function body). `seed:create <name>` writes `<name>.sql` (no version prefix: seeds sort by name). `migration:run --seed` and `migration:fresh --seed` run the seeds after a successful run.
- **Kysely and kysely-ctl differences this plan adds** (each becomes a K-row when its phase lands): `database:create|drop|reset` (kysely-ctl has none); the guard (none in kysely-ctl); seeds in one transaction each and name order (kysely-ctl: no transaction, `readdir` order); `migration:fix` (none); `migration:fresh` (none); `sql` output format; config precedence and `.env` handling (kysely-ctl uses c12 with `.env.<environment>` files).

## Owner picks (decided 2026-12-14)

- **Q1: drivers are Cargo features.** `postgres` and `sqlite`, both on by default; the release archives carry both, and an embedder with `default-features = false` compiles only the driver it enables. A URL whose driver is compiled out fails naming the feature. Rejected: both drivers always (every embedder compiles tokio-postgres and deadpool).
- **Q2: SQL seeds only.** An `.rs` file in `seeds/` is an error that names the limit; Rust seeds become a roadmap entry in phase 8. Rejected: a `kiseri::seeds!` macro and a `Seed` type now (new public surface with no user yet).
- **Q3: `kiseri sql` prints an aligned text table; `--json` prints one JSON array of row objects** through `serde_json` (approved for core; added to `kiseri-cli`). Rejected: a table only (scripts would parse text).
- **Q4: `migration:fresh` drops every table and view the introspector lists in the current schema** (Postgres with `cascade`, SQLite with `foreign_keys` off), then runs `migration:run`; types, sequences, and functions outside a table stay. Rejected: dropping and recreating the schema or the SQLite file (needs schema ownership, loses grants).

## Shape and enforcement points

| What | Where | The record |
| --- | --- | --- |
| Command set, config, guard as built | `architecture.md`, new D59+ entries; D12, D30, D31, D32, D33 updated where the build refines them | the P-decisions above and the owner picks |
| Every kysely-ctl difference | `architecture.md`, "Differences with Kysely" | a K-row per difference, in the commit that adds it |
| Commands and test recipes | `shape.md`, "Commands"; `justfile` | how to test the CLI on SQLite and Postgres |
| The user guide | `docsite/docs/guide/cli.md` (new), `migrations.md`, `installation.md`, `comparison.md`, `roadmap.md`; `crates/kiseri-cli/README.md`; `CHANGELOG.md` `[Unreleased]` | every command, `kiseri.toml`, the embedding example |

## Execution rules

- **Atomic commit per phase**, each with the message its heading names, pushed to this plan's draft pull request; the owner's go-ahead names the phases it covers.
- **Execution waits for the owner's go-ahead.** The closing ledger commit rides the last phase; merging waits for the owner.
- **New public items** are the ones P1 names plus the command and flag set of D12; any other `pub` item goes in the phase report for the owner.
- **No new dependency** beyond `clap`, `clap_complete`, `toml`, `serde`, `tokio` and `serde_json` (Q3).
- **Tests never touch a database they did not create:** SQLite tests use files under `std::env::temp_dir()`; Postgres tests create and drop their own uniquely named databases through `database:create`/`database:drop`.
- **Per-phase validation runs before each phase's commit**; every phase runs `just verify`.
- **`Since v0.1.0.`** on every new public item.

## Phases

1. **CLI library, config discovery, and driver dispatch.** Workspace dependencies; `[lib]` plus the binary calling `kiseri_cli::main()`; `Cli` with the global flags; `Command` with every D12 group declared (commands of later phases return "not implemented yet" until their phase); `Context` (P2 config, P3 `.env`, P4 driver); `init` (writes `kiseri.toml` with every key commented and creates `migrations/`, refusing to overwrite); `completions <shell>`. Validation: unit tests for discovery (nested dirs, `-C`, `-c`), precedence, `${VAR}`, the `.env` parser (each rule and a malformed line), the URL dispatch and password masking; `kiseri init` and `kiseri completions zsh` run under `/tmp`. _Commit: `feat(cli): parse commands and resolve kiseri.toml, .env, and the database URL`._
2. **Migration commands.** `migration:create` (P6), `run` (`--allow-unordered`, `--ignore-checksum`), `rollback` (default batch, `--step N`, `--to <name>`), `reset` (guarded), `status` (a table: name, state, batch, applied at), `fix` (P10); output and exit codes (P5); the guard (P8). Validation: integration tests in `crates/kiseri-cli/tests/` that run the built binary (`CARGO_BIN_EXE_kiseri`) against SQLite files: create, run, status, rollback forms, reset, an out-of-order file, a changed checksum, fix; the guard refuses a remote URL on a non-terminal stdin and passes with `--force`. Postgres variants run under `just test-pg`. _Commit: `feat(cli): run, roll back, reset, and inspect migrations`._
3. **Rust migrations through the user's binary.** P7: runner exec and exit code; `kiseri_cli::run`. Validation: a test whose runner is a small test binary built from `crates/kiseri-cli/tests/` that calls `kiseri_cli::run` with `Migration::rust` entries, driven through `kiseri migration:run` and `migration:status`; a folder with `.rs` and no runner fails naming the key. _Commit: `feat(cli): delegate Rust migrations to the user's binary`._
4. **Database group and migration:fresh.** P9 and Q4; both guarded. Validation: SQLite create, drop (with `-wal`/`-shm`), reset, fresh; on Postgres, create and drop a scratch database named per test run, and fresh in it. _Commit: `feat(cli): create, drop, and reset databases, and add migration:fresh`._
5. **Seeds.** P11 and Q2: `seed:create`, `seed:run` (`--only <name>`), `migration:run --seed`, `migration:fresh --seed`. Validation: name order, a failing seed rolls back and stops the run, `--only`, a function body in a statement block. _Commit: `feat(cli): create and run seeds`._
6. **The sql command.** Q3; non-select statements print the affected row count. Validation: a select with NULL, text, integer, real, and blob columns on SQLite and Postgres; a syntax error exits 1 with the database's message. _Commit: `feat(cli): run one-off queries with kiseri sql`._
7. **Docsite sync.** `guide/cli.md` (every command, `kiseri.toml` with every key, precedence, the guard, embedding with `#[command(flatten)]` and `kiseri_cli::run`), the CLI sections of `migrations.md`, `installation.md`, `comparison.md`, `roadmap.md`, `crates/kiseri-cli/README.md`, `CHANGELOG.md`. Every Rust snippet compiles (doc test or a scratch crate); every shell snippet is run under `/tmp`. Validation: `just docsite-build`, `rumdl check`. _Commit: `docs: document the kiseri CLI`._
8. **Agent docs sync, ledger close, handover.** `architecture.md` D-entries and the K-rows not yet added, `shape.md` (CLI test commands), `rules.md` if a rule changed, roadmap Phase 3 `landed`, index rows, handover-00004. Validation: the docs' claims diff-checked against the tree; `grep -c '^- status'` agrees with the index. _Commit: `docs: record the CLI as built and close plan-00004`._
9. **Final validation.** The matrix below over the tree as it stands, plus `security-review` (the URL handling and the identifier quoting of `database:create`) and `rust-verify-harden`. _Commit: none if green; a fix gets its own `fix(cli): …` commit._

## Test matrix

| What | How | Green |
| --- | --- | --- |
| Unit | `cargo nextest run -p kiseri-cli` | config, `.env`, URL, templates, fix renames |
| CLI on SQLite | `cargo test -p kiseri-cli` (binary against files under `temp_dir`) | every command's output and the database state |
| CLI on Postgres | `just test-pg` extended to `-p kiseri-cli` | migration, database, seed, and sql commands against scratch databases |
| Live run | `kiseri init`, `migration:create`, `migration:run`, `status`, `rollback`, `seed:run`, `sql` under `/tmp` | output as documented in `guide/cli.md` |
| Lint and docs | `just verify` | 0 warnings, all tests |
| Features | `just hack` | every feature alone (`postgres` and `sqlite` alone) |
| Supply chain | `just deny` | new dependencies pass |
| Docsite | `just docsite-build`, `rumdl check` | builds, no lint |
| Packaging | `cargo package --workspace` | `kiseri-cli` packages with its library |
| E2E | n/a beyond the live run: the CLI is the end-to-end surface | — |

## Explicitly out of scope

- Turso and libSQL drivers in the CLI (their crates are empty).
- Postgres TLS in `connect` (roadmap RI-4); a `sslmode=require` URL fails with the driver's error.
- Colour output, a `--quiet` or `--verbose` flag, and `.env.<environment>` files.
- `kiseri codegen` (Phase 5).
