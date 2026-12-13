---
status: in-progress
created: 2026-12-13T20:24:30+07:00
updated: 2026-12-13T21:02:39+07:00
phases:
    - id: 1
      title: Schema node tree and DDL compilation
      status: committed (3567f16)
      note: DDL nodes, transformer and visitor arms, compiler visits, strict DataTypeNode (Error::InvalidDataType), E'...' text on Postgres through a new append_string_literal hook. Fires the trigger of issue-00001 item 3 (the ledger flip waits for phase 8). Live round trip on SQLite and Postgres through compiled nodes. Docs sync stays in phase 8, as the plan says.
    - id: 2
      title: Schema builders
      status: committed (5ebbda6)
      note: SchemaModule and the five builders (create_table, alter_table, drop_table, create_index, drop_index), add_column and add_column_with and the same _with split for constraints. tests/schema.rs ports 88 of Kysely's 147 testSql cases (59 skipped, listed in its module doc); each builder runs on in-memory SQLite and a real Postgres. New public names beyond the plan are listed in the phase report.
    - id: 3
      title: SQLite and Postgres introspectors
      status: committed (11cd804)
      note: DatabaseIntrospector, Dialect::create_introspector, QueryCreator::introspection() returning an Introspection handle (get_schemas, get_tables, get_tables_with), plus is_foreign on TableMetadata. The Postgres query finds auto-increment through pg_depend and checks schema privilege by oid, so a concurrent drop of a schema cannot fail it. Tests on in-memory SQLite and Postgres, including a transaction.
    - id: 4
      title: Migration sources, SQL files, and checksums
      status: pending
      note: —
    - id: 5
      title: Migrator
      status: pending
      note: —
    - id: 6
      title: migrations! macro
      status: pending
      note: —
    - id: 7
      title: Docsite sync
      status: pending
      note: —
    - id: 8
      title: Agent docs sync, ledger close, handover
      status: pending
      note: —
    - id: 9
      title: Final validation
      status: pending
      note: —
---

# Create tables and run migrations: schema builders, introspectors, and the Migrator

## Objective

Roadmap Phase 2 (`roadmap/roadmap-00001-port-phases.md`): after plan-00002 the four query builders run; after this plan `db.schema().create_table("wizard")…execute()` runs DDL on SQLite and Postgres, `db.introspection()` lists tables and columns, and `Migrator::new(&db, migrations).migrate_to_latest()` applies SQL and Rust migrations with batches, per-migration transactions, checksums, and the Postgres advisory lock (D8, D11, D24 to D28, D33). The plan stops before the CLI (Phase 3: commands, `kiseri.toml`, seeds, the destructive guard, `migration:create` templates), the Turso and libSQL drivers (D2), and the Phase 4 surface.

## Current state (verified in the tree, 2026-12-13)

- **No DDL anywhere.** `RootNode` has `Select`, `Insert`, `Update`, `Delete`, `Raw` only (`crates/kiseri/src/operation_node/root_node.rs:9`); `QueryCreator` has the four query entry points and nothing else (`crates/kiseri/src/query_creator.rs:14`); `kiseri.rs:1` says the schema module is not ported. A search for `Migration` in `crates/` finds nothing.
- **Dialect without introspector or lock.** `Dialect` has the compiler, adapter, driver, and cancel strategy (`crates/kiseri/src/dialect/dialect.rs:17`); `DialectAdapter` has `supports_returning` and `supports_transactional_ddl` only (`dialect_adapter.rs:6`), its module doc says "without the migration lock methods". `SqliteAdapter::supports_transactional_ddl` returns `false` (`crates/kiseri/src/dialect/sqlite/sqlite_adapter.rs:16`), Kysely's conservative value.
- **A pinned connection exists.** `Kiseri::connection` pins one connection for a closure (`crates/kiseri/src/transaction.rs:172`); `Transaction` and `Connection` both deref to `QueryCreator` (`transaction.rs:40`, `:57`). The begin, commit, and rollback commands are on `DatabaseConnection` (`crates/kiseri/src/driver/mod.rs:175`), reachable crate-internally through `Pinned` (`executor.rs`).
- **Text immediates are half-escaped.** `append_immediate_value` (`crates/kiseri/src/query_compiler/default_query_compiler.rs:70`) quotes text through `sanitize_string_literal` (`:61`), which doubles `'` only. `issue-00001` item 3 names its trigger: the first code path that makes a text value immediate. Kysely's `defaultTo('…')` makes one (DDL takes no parameters), so phase 1 fires the trigger.
- **Macros crate has the derive only.** `#[proc_macro_derive(FromRow)]` (`crates/kiseri-macros/src/lib.rs:38`), re-exported by `kiseri` behind `derive` (`crates/kiseri/src/lib.rs:50`).
- **`sha2` is approved but not declared** (`rules.md`, "Dependencies"; absent from `[workspace.dependencies]` in `Cargo.toml`).
- **Decisions this plan implements:** D8 (SQL and Rust migrations, two ways to run), D11 (file names, versions, duplicates), D24 (`kiseri_migration` table, advisory lock), D25 (batches and rollback), D26 (one transaction per migration, recorded inside it), D27 (out-of-order and missing are errors), D28 (SHA-256 checksums), D32 (`migrations!` resolves against `CARGO_MANIFEST_DIR`), D33 (`Migrator` operations and hooks). Kysely source: `schema/`, `operation-node/` DDL nodes, `parser/data-type-parser.ts`, `parser/default-value-parser.ts`, `dialect/*-introspector.ts`, `dialect/*-adapter.ts`, `migration/migrator.ts`, and the tests `test/node/src/schema.test.ts`, `introspect.test.ts`, `migration.test.ts`, at the commit in `research/kysely.md`.

## Decisions

Proposed 2026-12-13; the owner's approval of this plan settles them. The owner approved P1 to P11 and the recommended answer to each of Q1 to Q4 on 2026-12-13. On 2026-12-13 the owner also approved the public names phases 1 to 3 added beyond the plan: `Error::InvalidColumnDefinition`, the enums `OnModifyForeignAction`, `OnCommitAction`, `DropConstraintModifier`, the methods `column_expr`, `as_expr`, `as_`, `drop_column_with` (with `DropColumnBuilder`), `Introspection::get_tables_with`, the field `TableMetadata.is_foreign`, and `rename_constraint` returning `AlterTableExecutor`.

- **P1: `QueryCreator::schema()` returns `SchemaModule`** with `create_table`, `alter_table`, `drop_table`, `create_index`, `drop_index` (Kysely's `db.schema`). On `QueryCreator`, not `Kiseri`, so `trx.schema()` and `conn.schema()` work through the deref, as a Kysely transaction is a `Kysely`. Each builder takes `self`, has `compile()` and `execute() -> Result<()>`. Rejected: a schema method on `Kiseri` only (a migration runs inside a transaction).
- **P2: port every method of Kysely's table, column, index, and drop builders that SQLite or Postgres can run.** Left out: MySQL or MSSQL only (`unsigned`, `modifyColumn`, `addIndex`/`dropIndex` on alter table, `identity`), and the builders for views, schemas, types, and materialized views (Phase 4). `autoincrement` compiles as Kysely's does per dialect. Rejected: a hand-picked subset (every gap becomes a raw-SQL workaround in migrations).
- **P3: data types parse strictly (D16).** `IntoDataType` for `&str` accepts Kysely's list in `data-type-parser.ts` (`integer`, `bigint`, `text`, `varchar(255)`, `numeric(10, 2)`, `timestamptz`, `jsonb`, `uuid`, …); any other text is `Error::InvalidDataType` from `compile()`. An `Expression` (`sql::raw("int4range")`) is the escape hatch, so dynamic text still needs `AssertSqlSafe` (D38). Rejected: any `&str` as raw SQL (reopens the hole D38 closed).
- **P4: defaults are immediate values, as in Kysely.** `default_to(impl IntoOperand)` writes the value inline; text goes through `sanitize_string_literal`. The Postgres compiler overrides it to write `E'…'` with `\` and `'` doubled, which is correct whatever `standard_conforming_strings` says; SQLite keeps `'` doubling (no backslash escapes). Bytes and non-finite floats stay `Error::InvalidImmediateValue`. Closes `issue-00001` item 3. Rejected: rejecting text defaults (the most common default).
- **P5: `Dialect::create_introspector()` returns `Arc<dyn DatabaseIntrospector>`; `QueryCreator::introspection()` hands it the creator.** `get_schemas()`, `get_tables(options)` returning Kysely's `TableMetadata { name, schema, is_view, columns }` and `ColumnMetadata { name, data_type, data_type_schema, is_nullable, is_auto_incrementing, has_default_value, comment }`. The SQLite introspector reads `sqlite_master` and `pragma_table_info`, the Postgres one `pg_catalog`, both ported from Kysely's queries. `compile_only()` dialects return an introspector whose calls fail with `Error::NoDriver`.
- **P6: `DialectAdapter` gains `acquire_migration_lock` and `release_migration_lock`** (Kysely's adapter methods) taking the pinned `&QueryCreator`; the default does nothing. Postgres takes `pg_advisory_lock` on a fixed 64-bit key, with Kysely's `lock_timeout` handling (`postgres-adapter.ts`). SQLite relies on its single connection (D24). `SqliteAdapter::supports_transactional_ddl` becomes `true` (SQLite rolls back DDL; a test proves it), and the Migrator opens a transaction per migration when the adapter says so and the migration does not opt out (D26). Rejected: a lock table (D24).
- **P7: a migration is a value; no provider trait.** `kiseri::migration::Migration { name, version, checksum, transaction, kind }`, where `kind` is SQL text (`up` and optional `down` statements) or Rust functions. Two sources make the list: `kiseri::migrations!("migrations")` (both kinds, embedded at compile time) and `kiseri::migration::read_sql_dir(path)` (SQL files at run time, for the CLI binary; an `.rs` file in the folder is an error that points at the macro). `Migrator::new(&db, impl IntoIterator<Item = Migration>)`. Rejected: Kysely's `MigrationProvider` trait (one implementation per source and nothing else varies).
- **P8: SQL files are split as goose splits them.** `-- +kiseri Up`, `-- +kiseri Down`, `-- +kiseri NO TRANSACTION`, `-- +kiseri StatementBegin` / `StatementEnd`; outside a block a statement ends at a line whose last non-comment character is `;`. Each statement runs as its own `RootNode::Raw`, since Postgres prepares one statement at a time. A file without `-- +kiseri Up`, an unclosed block, or a marker outside the known set is `MigrationError::Parse { file, line, message }`. File text is trusted developer input and wrapped in `AssertSqlSafe` at one place, with a comment saying why.
- **P9: Rust migrations are free functions.** A file defines `pub async fn up(db: &kiseri::QueryCreator) -> kiseri::Result<()>`, optionally `down` with the same signature and `pub const TRANSACTION: bool = false;`. The macro mounts each file with `#[path]`, parses it with `syn` to find `down` and `TRANSACTION`, wraps the functions in boxed futures, and embeds the text with `include_str!` so the checksum is the file text (D28) and edits recompile. The checksum is computed at run time in `kiseri` with `sha2`, so `kiseri-macros` gains no dependency. A new file needs `cargo:rerun-if-changed=migrations` in the user's `build.rs` unless tracked paths are stable on Rust 1.100 (phase 6 checks and documents the result). Rejected: a `Migration` trait users implement (boxed futures in user code).
- **P10: `Migrator` follows D33 and D25.** `new(&db, migrations)`, setters `table(name)` (default `kiseri_migration`), `allow_unordered(bool)`, `ignore_checksum(bool)`, `on_migrating`, `on_migrated`, `on_failed` (sync `Fn(&MigrationInfo…) + Send + Sync`; async work spawns its own task). Operations: `migrate_to_latest`, `migrate_up` (the next one), `migrate_down(n)` (the last n), `migrate_to(name)` (up or down to it), `rollback_batch`, `reset`, `status`. One run pins one connection, takes the lock, creates the table with `create table if not exists` through the schema builder, validates before touching anything (duplicates, D27, D28, Q3), then runs each migration and inserts its row (`executed_at` from the database's `current_timestamp`, `execution_time_ms` from `std::time::Instant`) in the same transaction. Writes the D24 table exactly.
- **P11: results return through `Result`.** Every operation returns `Result<Vec<MigrationResult>>` (`name`, `direction`, `batch`, `duration`). Failures are `Error::Migration(Arc<MigrationError>)`, an enum: `Failed { migration, cause, completed }` (the results before the failure), `ChecksumMismatch`, `OutOfOrder`, `Missing`, `DuplicateVersion`, `InvalidName`, `Irreversible`, `Parse`. `status()` returns `Vec<MigrationStatus>` (applied with batch and time, pending, changed, missing). Kysely returns `MigrationResultSet { error, results }`; a Rust caller wants `?`. Rejected: Kysely's shape (an `Ok` that holds an error).

## Owner picks (decided 2026-12-13)

- **Q1: the column callback.** Kysely's `addColumn(name, type, build?)` has an optional callback. Decided: two methods, `add_column(name, type)` and `add_column_with(name, type, |col| …)`, as D37 splits overloads. Rejected: the callback always (`|col| col` on every plain column).
- **Q2: features for the macro and the migrator.** Decided: rename `derive` to `macros`, covering `#[derive(FromRow)]` and `migrations!` (sqlx's split; nothing is released, so no alias), and compile the Migrator and `sha2` always, as Kysely ships its migrator in core. Rejected: keep `derive` and add a `migrations` feature for the macro; gate the Migrator and `sha2` behind `migrate`.
- **Q3: rolling back a migration without `down`.** Decided: validation fails with `MigrationError::Irreversible` naming it before anything runs, so a batch never half-rolls back. Rejected: Kysely's skip that keeps the row, which breaks D25's batch.
- **Q4: introspectors in this plan.** Decided: keep phase 3; roadmap Phase 2 names them and Phase 5 codegen needs them. Rejected: moving them to Phase 5 (the Migrator does not need them).

## Shape and enforcement points

| What | Where | The record |
| --- | --- | --- |
| Schema builders, introspectors, migrator layout | `shape.md`, the `kiseri` module table | `schema/`, `introspection/`, `migration/` |
| P1 to P11 as built | `architecture.md`, D50 onward | each with rejected alternatives and where kiseri differs from Kysely |
| SQL safety of migration files and data types | `rust.md`, "SQL safety"; `crates/AGENTS.md` | the one `AssertSqlSafe` site, strict data types, `E'…'` on Postgres |
| User guide | `docsite/docs/guide/schema.md`, `migrations.md` (new); `roadmap.md`, `comparison.md`, `index.md` | "Planned" removed where it ships; examples run |
| Closed finding | `issue-00001` item 3 → `resolved` | P4, the phase 1 commit |
| Roadmap | Phase 2 → `taken (plan-00003)`, then `landed` | Phase 3 → `next` |

## Execution rules

- Branch `feat/schema-and-migrations` from `main`; release target v0.1.0, so every new public item's doc comment ends with `Since v0.1.0.`
- Atomic commit per phase with the message in its heading; the owner's go-ahead for a phase authorizes its commit and nothing else. Phases run in order; 1 to 6 go to `executor`, 9 to `tester` plus the main thread for the audits.
- Each phase that changes emitted SQL lands snapshot tests (SQL and parameters) for SQLite and Postgres; each that runs SQL lands tests against in-memory SQLite and `just test-pg`.
- New dependency: `sha2` (approved) in `kiseri`, phase 4. Any other crate stops the phase and asks.
- Test databases: scratch SQLite files under `/tmp`, the per-test Postgres schemas of `crates/kiseri-postgres/tests/common/mod.rs`. Nothing drops a database or schema it did not create.
- Stop and ask when Kysely's source contradicts a P decision, or a public name not in this plan is needed.
- E2E is n/a: there is no CLI command until Phase 3; the docsite snippets are the user-level check.

## Phases

1. **Schema node tree and DDL compilation** — the DDL nodes Kysely has for P2 (`CreateTableNode`, `AlterTableNode`, `DropTableNode`, `CreateIndexNode`, `DropIndexNode`, `ColumnDefinitionNode`, `DataTypeNode`, `DefaultValueNode`, `GeneratedNode`, `ReferencesNode`, the constraint nodes, `AddColumnNode`, `DropColumnNode`, `RenameColumnNode`, `AlterColumnNode`, `Add/Drop/RenameConstraintNode`), `RootNode` variants, transformer and visitor arms, `DefaultQueryCompiler` visits ported from `default-query-compiler.ts`, the data-type parser (P3), and the Postgres `sanitize_string_literal` override (P4). Validation: node-level compile tests per dialect; a text default with `'` and `\` compiles to `E'…'` on Postgres and round-trips through a live `create table … default` on both databases; `just verify`. _Commit: `feat(core): compile create, alter, and drop statements`._
2. **Schema builders** — `SchemaModule` and the five builders with the column, constraint, and foreign-key callbacks (P1, P2), `compile()` and `execute()`. Validation: `crates/kiseri/tests/schema.rs` ports `schema.test.ts` cases for SQLite and Postgres with exact SQL; each builder runs once against in-memory SQLite and `just test-pg`. _Commit: `feat(core): add the schema builders`._
3. **SQLite and Postgres introspectors** — `DatabaseIntrospector`, `Dialect::create_introspector`, `QueryCreator::introspection`, both implementations (P5). Validation: `introspect.test.ts` cases on in-memory SQLite and `just test-pg` (tables, views, nullable, defaults, autoincrement, serial and identity columns). _Commit: `feat(core): introspect SQLite and Postgres schemas`._
4. **Migration sources, SQL files, and checksums** — `Migration`, the file-name parser (D11: six-digit and timestamp versions, numeric sort, duplicates naming both files), the marker parser (P8), `read_sql_dir`, SHA-256 checksums (`sha2`). Validation: unit tests for every marker, an unclosed block, a missing Up, a Postgres function inside `StatementBegin`/`End`, `000002` sorting before `20261213120000`, a duplicate version; `cargo deny check`. _Commit: `feat(core): read SQL migration files`._
5. **Migrator** — the adapter lock methods and `SqliteAdapter` flag (P6), `Migrator` (P10), `MigrationError` and results (P11). Riskiest phase: it writes to user databases. Undo: the phase is one commit with no schema of its own beyond `kiseri_migration`; revert it. Validation: `migration.test.ts` cases plus D25 to D28 on SQLite and Postgres: a failing migration leaves no row and no DDL (Postgres and SQLite), `NO TRANSACTION` runs `create index concurrently` on Postgres, two concurrent `migrate_to_latest` on Postgres apply each migration once, rollback undoes exactly the last batch, a changed file fails unless `ignore_checksum`, out-of-order fails unless `allow_unordered`, hooks fire in order. _Commit: `feat(core): run migrations with batches, checksums, and locking`._
6. **`migrations!` macro** — in `kiseri-macros` (P9), re-exported by `kiseri` (Q2). Validation: a fixture folder under `crates/kiseri/tests/` with one SQL and two Rust migrations (one without `down`, one with `TRANSACTION = false`) runs through `Migrator` on in-memory SQLite; a bad file name and a duplicate version give a compile error naming the file; the tracked-path question in P9 answered in the phase note. _Commit: `feat(macros): embed migrations with migrations!`._
7. **Docsite sync** — `guide/schema.md` and `guide/migrations.md` (both kinds, running from `main`, hooks, rollback, status, the `build.rs` line if P9 needs it), `_meta.json`, `roadmap.md` (Phase 2 shipped), `comparison.md` (drop "Planned" from migrations and rollback; the CLI row stays planned), `index.md`, the crate READMEs where they list features, `CHANGELOG.md` `[Unreleased]`. Validation: every Rust snippet run in a scratch crate against SQLite and Postgres; `just docsite-build`; `rumdl`. _Commit: `docs: document schema builders and migrations`._
8. **Agent docs sync, ledger close, handover** — D50 onward in `architecture.md` (P1 to P11 as built, the Kysely differences), `shape.md`, `rust.md`, `crates/AGENTS.md`, `kiseri.rs:1` and `dialect_adapter.rs` module docs, `issue-00001` item 3 resolved, roadmap Phase 2 landed and Phase 3 next, `index.md`, `handover-00003`, the plan archived. Validation: every cited `file:line` re-checked; `grep -c '^- status'` agrees with the issue `count`. _Commit: `docs: close the schema and migrations plan`._
9. **Final validation** — the matrix below over the tree as it stands, `rust-verify-harden`, and `security-review` (P3, P4, and P8 touch quoting and raw SQL). Findings below medium go to a new issue file. Validation: the matrix green. _Commit: none if green; fixes get their own `fix:` commit._

## Test matrix

| What | How | Green |
| --- | --- | --- |
| SQL snapshots | `cargo nextest run -p kiseri` (`tests/schema.rs` and the node tests) | exact SQL and parameters per dialect for every builder method |
| Unit | `cargo nextest run -p kiseri -p kiseri-macros` | file names, markers, checksums, validation errors |
| SQLite | `just test-sqlite` | DDL, introspection, the Migrator suite, the macro fixture |
| Postgres | `just test-pg` | DDL, introspection, the Migrator suite, advisory lock under two runs, `concurrently` |
| Lint | `just lint` | 0 warnings |
| Features | `just hack` | each feature alone builds and tests |
| Full gate | `just verify` | green |
| Supply chain | `just deny` | `sha2` passes |
| Docsite | snippets in a scratch crate; `just docsite-build` | every snippet runs; the build passes |
| CLI | n/a: no command until Phase 3 | — |
| E2E | n/a: no binary surface | — |

## Explicitly out of scope

- **The CLI, `kiseri.toml`, seeds, `migration:fix`, and the destructive guard** — Phase 3 (D12, D29 to D33).
- **Views, schemas, types, materialized views, comments** — Phase 4; raw SQL covers them in a migration meanwhile.
- **A schema-qualified migration table** (Kysely's `migrationTableSchema`) — D30 has `table` only; opens on request.
- **Turso and libSQL** — deferred (D2); their crates gain nothing here.
- **Converting a database migrated by Kysely** — D24 says a one-time conversion; no tool for it.
