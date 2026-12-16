---
status: done
created: 2026-12-16T21:00:00+07:00
updated: 2026-12-16T21:54:43+07:00
phases:
    - id: 1
      title: Typed column handles and the typed where
      status: done
      note: kiseri::table, IntoReference::Operand, the typed signatures; K105 to K108 and D72; coherence forced a per-type OperandFor table (see D72)
    - id: 2
      title: The Table derive
      status: done
      note: derive Table with the handles, the Table impl, and FromRow; T9 to T11 recorded; K108 settled
    - id: 3
      title: Typed inserts and updates
      status: done
      note: ComparableWith, IntoWriteTable, New and Patch with IntoRow, IntoAssignments, and set_from; K109; an empty patch is the existing EmptyUpdate
    - id: 4
      title: schema:generate
      status: done
      note: kiseri-cli schema/ (types, names, render), the [schema] output key, --output, --stdout; K111 and the P5 record in D72; golden files for SQLite and Postgres, compiled and used; a file it did not write is never overwritten
    - id: 5
      title: Example crate and docsite sync
      status: done
      note: examples/sqlite-typed-queries, the Typed queries guide (index and writes), cli/schema.md, configuration, limitations, roadmap, releases, homepage status, and the four comparison pages; every snippet run in a scratch crate
    - id: 6
      title: Agent docs sync and ledger close
      status: done
      note: D72 (T1 to T15, P1 to P6), D3, D12, K1, K105 to K109 and K111; shape, rust, crates/AGENTS, index, roadmap; plan and handover-00011 archived, handover-00012 written
    - id: 7
      title: Final validation
      status: done
      note: matrix, rust-verify-harden, security-review over origin/main..HEAD, CI green on Postgres 17, 18, 19; see handover-00012
---

# The typed layer: column handles, a Table derive, and schema:generate

## Objective

Roadmap Phase 5 ("typed layer", D3) is the last phase before v0.1.0. Today every table and column is a string, so a typo or a wrong value type is an error from the database at run time. After this plan the following hold:

- A `#[derive(Table)]` struct gives typed handles (`Wizard::TABLE`, `Wizard::NAME`) that the existing builders accept wherever a string table or column goes.
- `and_where` rejects a value of the wrong type at compile time.
- The same derive decodes rows and builds typed inserts and updates.
- `kiseri schema:generate` writes those structs from a live database through the introspector.

The boundary: the typed layer produces the same operation nodes as the string builder (D3). It adds no new node, no SQL a string query cannot produce, and no type-state that tracks the selected columns.

## Current state (verified in the tree, 2026-12-16, `main` at `fe2eed1`)

- **Inputs are traits over strings.**
  - `IntoReference` is implemented for `&str`, `String`, `Expression`, and `SelectQueryBuilder` (`crates/kiseri/src/parser/reference_parser.rs:83`).
  - `IntoTable` covers `&str`, `String`, and `AliasedExpression` (`parser/table_parser.rs:13`).
  - `IntoNames` returns `Vec<String>` (`reference_parser.rs:170`).
  - `IntoRows` takes `(column, Value)` pairs (`parser/insert_values_parser.rs:26`).
  - `IntoOperand` covers the scalar types, `Option`, lists, and `Expression` (`parser/value_parser.rs:55`).
- **`and_where` does not link its sides.** `and_where(lhs: impl IntoReference, op, rhs: impl IntoOperand)` is generated for every filterable builder by the macro in `crates/kiseri/src/query_builder/mod.rs:114`. Nothing ties the type of `rhs` to the column on `lhs`. `on_conflict_builder.rs:112` has its own copy.
- **Other builder entry points:**
  - `UpdateQueryBuilder::set(column: impl IntoReference, value: impl IntoOperand)` (`update_query_builder.rs:71`).
  - `InsertQueryBuilder::values(rows: impl IntoRows)` (`insert_query_builder.rs:111`).
  - The join shorthands take `lhs: &str, rhs: &str` (`query_builder/mod.rs` around :171).
- **Decoding.**
  - `execute_as`, `execute_take_first_as`, and `stream_as` take `T: FromRow` (`query_builder/mod.rs:374`, `:382`, `:428`).
  - `#[derive(FromRow)]` lives in `crates/kiseri-macros/src/from_row.rs`, with SQLx's attribute set in the `kiseri` namespace (D44). Its compile-fail cases are doc tests, because `trybuild` is not approved.
- **Introspection.** `DatabaseIntrospector::get_tables` returns `TableMetadata { name, schema, is_view, is_foreign, columns }`. `ColumnMetadata` has `name`, `data_type`, `data_type_schema`, `is_auto_incrementing`, `is_nullable`, `has_default_value`, and `comment` (`crates/kiseri/src/introspection/mod.rs:65`, `:82`, `:137`).
- **CLI.**
  - The commands use colon names (D12): `migration:*`, `seed:*`, `database:*`, `sql` (`crates/kiseri-cli/src/cli.rs`).
  - `kiseri.toml` has the sections `database_url`, `[migrations]`, and `[seeds]`, with `deny_unknown_fields` (`crates/kiseri-cli/src/config.rs:25`).
  - No `schema:` command exists (searched `rg -n "schema:" crates/kiseri-cli/src`).
- **Records.**
  - D3 promises "`#[derive(Table)]` plus `kiseri codegen` from the introspector".
  - K1 records the untyped-first difference.
  - The roadmap row says "parked (unlock: Phase 1 ships and the untyped API settles)". Phase 4 settled the untyped API.

## Owner picks (decided 2026-12-16)

| ID | Question | Pick |
| --- | --- | --- |
| T1 | The shape of the typed layer | Typed column handles over the existing builders. No full type-state builder. |
| T2 | Generated and default columns on insert and update | The derive generates `New<Name>` and `<Name>Patch`. |
| T3 | The CLI command | `schema:generate` |
| T4 | Release | In v0.1.0. New items end with `Since v0.1.0.` |
| T5 | Typed where | The same `and_where`. A typed `lhs` constrains `rhs`, and a string `lhs` accepts any operand, as today. |
| T6 | Handle names | Associated consts: `Wizard::TABLE`, `Wizard::NAME` |
| T7 | `Table` and `FromRow` | One derive. `#[derive(Table)]` also implements `FromRow`. |
| T8 | The patch method on update | `set_from(patch)` |
| T9 | Mixing a handle with a string or an expression in `and_where_ref` and the joins (2026-12-16, after Phase 1) | Allowed. One new public trait carries it; it lands at the start of Phase 3. |
| T10 | The table argument of a write statement (2026-12-16, after Phase 1) | `insert_into`, `update_table`, `delete_from`, and `merge_into` take a new bound that accepts `&str` and `TableRef` only, so no alias goes into a write. It lands at the start of Phase 3. |
| T11 | The closed per-type operand table and the two hidden bare methods (2026-12-16, after Phase 1) | Stay as they are (K106, K107). |
| T12 | The insert attribute that makes a `New` field optional (2026-12-16, after Phase 2) | `#[kiseri(db_default)]`. `default` keeps its `FromRow` meaning (`Default::default()` when the column is missing). |
| T13 | The Phase 3 mixing trait and nullable keys (2026-12-16, after Phase 2) | `Option<V>` meets `V` in handle joins and `and_where_ref`, so a nullable foreign key joins its primary key. |
| T14 | Where the derive is exported (2026-12-16, after Phase 2) | `kiseri::table::Table` only, beside the trait; no root `kiseri::Table`. |
| T15 | The generated file and the lints of a user crate (2026-12-16, after Phase 5) | The generated schema file stays plain. The docs tell users to put `#[allow(dead_code, unreachable_pub)]` on `mod schema;`; the generator changes nothing. |

## Decisions

- **P1. The handle types live in a new module, `kiseri::table`.**
  - **Types.** `TableRef<T>` is the table handle and `Column<T, V>` the column handle, where `T` is the table struct and `V` the Rust type of the column.
  - **Trait.** `Table` is the trait the derive implements. It carries the table name, the optional schema, and the column list.
  - **Construction.** Each handle is `Copy` and built as a `const`, so `Wizard::NAME` costs nothing.
  - **Rejected:**
    - Putting them in `kiseri::schema`, which already holds the DDL builders.
    - A new crate (AGENTS.md: extend an existing crate).
- **P2. A column handle writes a table-qualified reference.** `Wizard::NAME` compiles to `"wizard"."name"`, with the schema when the struct names one.
  - **Why.** A handle is used in joins as often as in single-table queries, and an unqualified name is ambiguous there.
  - **Cost.** A typed table under an alias (`wizard as w`) is not reachable through handles in this plan; the string form stays for it. This is recorded as a K-row.
  - **Rejected:**
    - Unqualified names: wrong in joins.
    - An `alias::<W>()` handle family: a type-level alias system that no pick asked for.
- **P3. The typed where is an associated type on `IntoReference`, not a new method (T5).**
  - **The traits.**
    - `IntoReference` gains `type Operand: ?Sized` (the `rhs` constraint).
    - A new trait `OperandFor<C>` replaces the bare `IntoOperand` bound on `rhs` in `and_where`: `rhs: impl OperandFor<L::Operand>`.
  - **For strings, `Expression`, and subqueries:** `Operand = Untyped`, and `impl<O: IntoOperand> OperandFor<Untyped> for O`. Existing calls compile unchanged.
  - **For `Column<T, V>`:** `Operand = V`. The implementations of `OperandFor<V>` are:
    - any `X: Into<V>` (so `&str` fits a `String` column and `i32` fits an `i64` column);
    - `Option<X>` when `V` is an `Option`;
    - `Vec<X>` and `[X; N]` for `in`;
    - `Expression`, `SelectQueryBuilder`, and another `Column<_, V>` as escape hatches.
  - **Where the same rule applies:** `and_where`, `and_where_ref`, `on_conflict`'s `and_where`, `set`, and the join shorthands. For the joins, `lhs` and `rhs` become `impl IntoReference`, and two typed handles must share `V`.
  - **Outcome (Phase 1).** Coherence does block the blanket `X: Into<V>`: it overlaps with the `Untyped` impl and with the escape hatches (checked in a scratch crate). The smallest working alternative, in the tree, spells the accepted types per `V` in a macro table (`crates/kiseri/src/table.rs`); the public API is the one this decision lists. Recorded as K106 and D72.
  - **Rejected:**
    - Methods on the column (`Wizard::NAME.eq(..)`): owner pick T5.
    - A separate `and_where_typed`: T5.
- **P4. The derive (T6, T7, T2).** `#[derive(Table)] struct Wizard { .. }` generates:
  - **Handles.** `Wizard::TABLE` and one `pub const` per field (`NAME` for `name`, upper snake case), plus a `Table` impl.
  - **`FromRow`.** It reuses the `FromRow` code path, so `execute_as::<Wizard>()` works. Writing both derives on one struct fails with a clear error that points at the `FromRow` derive.
  - **`NewWizard`.**
    - Fields marked `#[kiseri(generated)]` are left out.
    - Fields marked `#[kiseri(db_default)]` become `Option<_>`, where `None` writes `default`.
    - Every other field is required.
    - It implements `IntoRows`, alone and in a `Vec`.
  - **`WizardPatch`.** Every field is `Option<_>`; generated fields are left out unless they are also marked `#[kiseri(updatable)]`. It implements the trait behind `set_from`.
  - **Table attributes:** `#[kiseri(table = "..", schema = "..")]`. The table name defaults to the snake case of the struct name, with no pluralizing.
  - **Field attributes:** `rename` and `rename_all` (shared with `FromRow`), `generated`, `db_default` (T12), and `skip`.
  - **Visibility.** The generated structs copy the visibility of the input struct.
  - **Rejected:**
    - Pluralized table names (Laravel style): Kysely's table names are written as the database has them, and Kiseri's sample tables are singular (`wizard`, `house`).
- **P5. `schema:generate` (T3).**
  - **Flow.** It connects as every command does (D62), runs `get_tables` (the migration table excluded, K71), and writes one `#[derive(Table)]` struct per table or view to a single file.
  - **Output path.** `[schema] output` in `kiseri.toml`, a new section, `deny_unknown_fields` kept. The default is `src/schema.rs`, relative to the config file. `--output <path>` overrides it. `--stdout` prints instead of writing.
  - **Type mapping.** Per dialect, from `data_type`. Nullable columns become `Option<_>`, and auto-incrementing columns get `#[kiseri(generated)]`. Columns with a default value get `#[kiseri(db_default)]`.
  - **Feature types.** The `uuid`, `jiff`, and `json` types map only when the user's crate enables the feature. Without a way to know that, the generator writes them unconditionally and its header comment names the features needed.
  - **Unknown types** map to `kiseri::Value`, with a comment naming the database type.
  - **Generated file.** It starts with a "generated by `kiseri schema:generate`, do not edit" comment, and its output is deterministic (sorted tables, column order kept), so a rerun shows a clean diff.
  - **Rejected:**
    - `codegen`: owner pick T3.
    - One file per table: more files to wire up for no gain at this size.
- **P6. Kysely is the reference for intent, not for mechanics.**
  - **Correspondence.** Kysely types queries through TypeScript generics over a database interface, `ColumnType<Select, Insert, Update>`, `Generated<T>`, and `Selectable`/`Insertable`/`Updateable`. Confirmed at the pinned commit `5c32a230` (Phase 1): `src/util/column-type.ts` for the column types, `src/parser/binary-operation-parser.ts` and `src/parser/reference-parser.ts` for the operand types, and `src/parser/update-set-parser.ts` for the update types. Kysely ships no code generator; `kysely-codegen` is a separate project.
  - **Recording.** Every difference is a K-row: handles instead of inferred result types, the qualified references, the derive-generated `New`/`Patch` structs, and `schema:generate` living in the CLI.

## Shape and enforcement points

| What | Where | The record |
| --- | --- | --- |
| The typed layer's API | rustdoc on `kiseri::table` and the derive | Each item ends with `Since v0.1.0.` |
| Differences from Kysely | `architecture.md`, "Differences with Kysely" | New K-rows from K105, and K1 updated to "typed layer shipped" |
| The decision | `architecture.md` | D72 records T1 to T8 and P1 to P6. D3 is updated to name `schema:generate` instead of `codegen`. |
| The CLI command | `architecture.md` D12 and the CLI section | `schema:generate` and the `[schema]` config section |
| Human docs | `docsite/docs/0.x/guide/` | A new "Typed queries" page (or directory, following `query-builder/`), the CLI page for `schema:generate`, `limitations.md` (aliases through strings only; no inferred result type), `releases.md` Unreleased, and the homepage status list |
| Example | `examples/sqlite-typed-queries/` | A crate of its own, as the other examples are |
| Roadmap | `roadmap-00001-port-phases.md` | Phase 5 landed |

## Execution rules

- **Branch and pull request.** One branch (`feat/typed-layer`) and one draft pull request. Each phase is one atomic commit with the message its heading names, and it carries its tests, K-rows, rustdoc, and docs. The pull request merges at the end, on the owner's word.
- **Execution waits for the owner's go-ahead,** which names the phases it covers.
- **Dependencies.** No new dependency without the owner's approval. `heck`-style case conversion is written by hand if it is not already in the tree; check `Cargo.lock` first.
- **Compile-fail cases are doc tests,** because `trybuild` is not approved (D44).
- **API surface.** Public API beyond P1 to P5 is an ask-first stop.
- **Validation before each commit.** Each phase runs `just verify`, `just hack`, `just test-sqlite`, and `just test-pg`.
  - Postgres reads `DATABASE_URL` from `.env.example`; never print it.
  - Keep `kiseri-pgsql-1` running.
- **Sample data** comes from Harry Potter or Dan Brown.

## Phases

1. **Typed column handles and the typed where.**
   - **Lands.**
     - `kiseri::table::{Table, TableRef, Column, Untyped, OperandFor}`, hand-implemented on a test struct.
     - `IntoReference::Operand`, `IntoTable` for `TableRef`, and `IntoNames` for `Column` and arrays and tuples of columns.
     - The `and_where`, `and_where_ref`, `set`, `on_conflict` `and_where`, and join-shorthand signatures from P3.
     - Kysely paths confirmed (P6).
   - **Validation.**
     - The existing suites pass unchanged, which proves that string calls still compile.
     - SQL snapshots per dialect for handle references, qualified, with a schema.
     - Compile-fail doc tests for a wrong value type and for a join over two different column types.
   - _Commit: `feat(core): typed column handles and a typed where`._
2. **The Table derive.**
   - **Lands.** `#[derive(Table)]` in `kiseri-macros`, re-exported under `macros` as `kiseri::table::Table`, beside the trait. It generates the handles, the `Table` impl, and the `FromRow` impl (P4), and errors on an extra `FromRow` derive. A derive cannot see the other derives of its struct, so the error is rustc's E0119 on the second impl, and `FromRow` refuses the `table` and `schema` attributes with a pointer to `Table`. The attributes of this phase are the container `table`, `schema`, and `rename_all`, and the `FromRow` field attributes; `generated`, `skip`, and the `New` and `Patch` attributes wait for Phase 3.
   - **Validation.**
     - Derive tests in `crates/kiseri/tests/`.
     - Compile-fail doc tests.
     - A conformance case: select through handles, then `execute_as` on SQLite and Postgres.
   - _Commit: `feat(macros): derive Table`._
3. **Typed inserts and updates.**
   - **Lands.**
     - First, T9 and T10: the trait that lets a handle and a string or expression meet in `and_where_ref` and the joins (K108), and the table bound of the four write entry points. The mix must also accept an `Option<V>` handle against a `V` handle (T13), because a nullable foreign key joins its primary key.
     - Then `New<Name>` and `<Name>Patch`, `IntoRows` for them, `UpdateQueryBuilder::set_from`, and the `generated`, `db_default`, and `updatable` attributes. `default` keeps its `FromRow` meaning ("`Default::default()` when the column is missing", also on `Table`), so the attribute that makes a `New` field optional is `db_default` (T12).
   - **Validation.**
     - SQL snapshots per dialect: a `default` for a `None` `db_default` field, and a patch writing only `Some` fields.
     - A patch with no `Some` field is an error that `compile()` returns. A new variant is ask-first; reuse the existing error for an update with no assignment if there is one.
     - A conformance case that inserts and updates through the structs.
   - _Commit: `feat(macros): typed inserts and updates`._
4. **`schema:generate`.**
   - **Lands.** The command, the `[schema]` section, `--output`, and `--stdout` (P5), with type-mapping tables for SQLite and Postgres.
   - **Validation.**
     - Unit tests per type mapping.
     - Golden-file tests of the generated text.
     - A test that the generated file compiles: generate from a fixture database into a test crate's module, then use it.
     - A live run against a scratch SQLite database under `/tmp`, and against a scratch Postgres database created and dropped in the same run.
     - `security-review` on the path handling and on names that come from the database: a table or column name that is not a Rust identifier becomes a raw identifier or gets `#[kiseri(rename)]`, never invalid code.
   - _Commit: `feat(cli): schema:generate writes Table structs from the database`._
5. **Example crate and docsite sync.**
   - **Lands.**
     - `examples/sqlite-typed-queries/`.
     - The "Typed queries" guide, the CLI page, `limitations.md`, `releases.md`, the homepage status, and the comparison pages that say "typed layer planned".
     - Every snippet is run before it is committed, and `just docsite-build` passes.
   - _Commit: `docs: typed queries guide and example`._
6. **Agent docs sync and ledger close.**
   - **Lands.**
     - In `architecture.md`: D72, the D3, D12, and K1 updates, and the new K-rows.
     - `index.md`, `shape.md`, `rust.md`, and `crates/AGENTS.md`.
     - The roadmap marks Phase 5 landed.
     - The plan archived, and a handover written.
   - _Commit: `docs: record the typed layer and close plan-00014`._
7. **Final validation.**
   - **Runs.** The matrix below, `rust-verify-harden`, `security-review` over `main..HEAD`, and PR CI green on Postgres 17, 18, and 19. Then the pull request is marked ready.
   - _Commit: none if green._

## Test matrix

| What | How | Green |
| --- | --- | --- |
| Unit and snapshots | `just verify` | Handle SQL per dialect; derive output; type mapping |
| Compile-fail | doc tests in `kiseri` and `kiseri-macros` | A wrong value type, mismatched join types, a duplicate `FromRow` |
| Integration | `just test-sqlite`, `just test-pg` | The typed conformance cases on both databases and both runtimes |
| Features | `just hack` | Every feature combination builds and tests |
| CLI | `kiseri schema:generate` on scratch SQLite and Postgres databases | The file compiles and round-trips a select, an insert, and an update |
| Docs | `just docsite-build`, `rumdl` | No dead links; every snippet run |

## Explicitly out of scope

- A type-state builder that infers the result type from `select` (T1).
- Typed handles for aliased tables (P2).
- Typed `returning` and typed expression builders (`eb.fn_`, `case`) beyond accepting handles as references.
- Generating migrations from structs, or diffing structs against the database.
- Turso and libSQL type mappings, which wait for those drivers.
