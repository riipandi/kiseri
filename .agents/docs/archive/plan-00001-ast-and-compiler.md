---
status: done
created: 2026-12-12T17:24:07+07:00
updated: 2026-12-12T18:17:35+07:00
phases:
    - id: 1
      title: Values, errors, compiled query, and the node tree
      status: done
      note: a85ac2e
    - id: 2
      title: Parsers for references, aliases, operators, and values
      status: done
      note: 7e27615
    - id: 3
      title: Query compiler with SQLite and Postgres dialects
      status: done
      note: 62cdcf4
    - id: 4
      title: Kiseri entry point and compile-only dialects
      status: done
      note: 2bed54e
    - id: 5
      title: Select, insert, update, and delete builders, expression builder, sql helpers
      status: done
      note: 5b25d00
    - id: 6
      title: Port Kysely's SQL expectations for SQLite and Postgres
      status: done
      note: 3c9873b
    - id: 7
      title: Docs sync, ledger close, handover
      status: done
      note: 14d16e6
    - id: 8
      title: Final validation
      status: done
      note: matrix green (176 unit and 61 parity tests, 14 doc tests, lint, KACHE=false just verify); no code change; open finding in issue-00001
---

# Build the query tree and compilers: untyped builders compile to SQLite and Postgres SQL

## Objective

Roadmap Phase 0 (`roadmap/roadmap-00001-port-phases.md`): the first public API of `kiseri`, with no I/O. After this plan, `Kiseri::new(PostgresDialect::compile_only())` (or SQLite) builds select, insert, update, and delete queries with Kysely's method names and compiles them to `CompiledQuery { sql, parameters }`, matching Kysely's own expected SQL for both dialects. The plan stops before execution: no driver, connection, row, or `execute()` (Phase 1).

## Current state (verified in the tree, 2026-12-12)

- **No API exists.** `crates/kiseri/src/lib.rs` is an 8-line crate doc; every other crate is a 3- to 20-line scaffold (`wc -l crates/*/src/*.rs`, 47 lines total).
- **No dependency is declared.** `[workspace.dependencies]` at `Cargo.toml:25` is empty. `thiserror` is approved for the error type (`rules.md`, "Dependencies").
- **Decisions this plan implements**, all in `architecture.md`: D3 (untyped builder), D4 (`Value`), D5 (object-safe traits), D7 (compilers live in `kiseri`), D13 (builders take `self`), D14 (errors surface from `compile()`), D15 (`AssertSqlSafe`), D16 (strict reference parsing), D17 (`Op`), D18 (`in ()` and `= None` rewrites), D21 (`Error` enum).
- **Kysely reference**: commit `5c32a230ee780f3392460da41f6b756d665b27f6` (`research/kysely.md`). `test/node/src/*.test.ts` hold expected SQL per dialect through `testSql(query, dialect, { postgres: { sql, parameters }, sqlite: { … } })`. `testSql(` counts: `select` 43, `delete` 37, `update` 25, `where` 27, `insert` 23, `join` 19, `order-by` 11, `raw-sql` 10, `sql-injection` 7, `group-by` 6, `having` 3, `sanitize-identifiers` 2 (`gh api …/contents/test/node/src/<file>.test.ts`, 2026-12-12). Some cases use features outside this plan (CTEs, `on_conflict`, functions).
- **Gates exist.** `just verify` runs format-check, check, lint, test, doc, deny (`shape.md`, "Commands"); `just test` uses nextest when installed (`justfile:107-109`).

## Decisions

- **P1 (2026-12-12, owner): `Kiseri` and a dialect exist from Phase 0.** `Kiseri::new(PostgresDialect::compile_only())` and `SqliteDialect::compile_only()`; builders hold an `Arc` to the instance's compiler and adapter, and `.compile()` takes no argument, as Kysely's builders do through their executor. Phase 1 adds the driver to the dialect and `execute()` to the builders without changing what this plan ships. Cost: the `Dialect` trait gains its driver method in Phase 1, a breaking change accepted before 1.0. Rejected: free builders with `.compile(&compiler)` (two ways to start a query from Phase 1 on).
- **P2 (2026-12-12, owner): two methods where Kysely overloads.** `where_(lhs, op, rhs)` and `where_expr(|eb| …)`; likewise `having`/`having_expr`, `on`/`on_expr` in join builders. `where_ref`, `having_ref`, `on_ref` keep Kysely's names. Rejected: one `where_` over an `IntoFilter` trait (tuples read poorly, compile errors confuse).
- **P3 (2026-12-12): nodes are one struct per Kysely node kind, joined by enums where Kysely accepts a union.** `SelectQueryNode`, `WhereNode`, `JoinNode`, `ReferenceNode`, and so on, each `Clone`, with `RootNode` (select, insert, update, delete, raw) and `ExpressionNode` (binary, unary, and, or, parens, value, value list, reference, raw, subquery) as enums. This keeps Kysely's file-per-node layout, lets `Transformer` have one method per kind, and makes an invalid tree unrepresentable where Kysely relies on `kind` strings. Rejected: one flat `Node` enum with ~100 variants (every transform matches everything); boxed `dyn` nodes (loses `Clone` and exhaustive matching).
- **P4 (2026-12-12): modules mirror Kysely's folders.** `operation_node/`, `parser/`, `query_builder/`, `query_compiler/`, `expression/`, `raw_builder/` (the `sql` module), `dialect/{sqlite,postgres}/`, `query_creator.rs`, `kiseri.rs`, `value.rs`, `error.rs`. A port of a Kysely file names it in the module doc. Rejected: a flatter layout (harder to compare file by file).
- **P5 (2026-12-12): parse errors ride the builder to `compile()`.** A builder method parses its input at once; the first failure is stored in the builder and returned by `compile()`, together with shape checks (no selection, empty insert, update without `set`). Builders stay infallible (D14). Rejected: an `Invalid` node variant (pushes error handling into every visitor).
- **P6 (2026-12-12): `Value` in this plan carries `Null`, `Bool`, `I64`, `F64`, `Text`, `Bytes`.** `From` impls cover Rust integers, floats, `&str`, `String`, `Vec<u8>`, `bool`, and `Option<T>`. The feature-gated `Json`, `Uuid`, and date and time variants (D4) land in Phase 1 with the drivers that bind them, so no feature exists before something tests it. Rejected: all variants now (features with no binding to test).
- **P7 (2026-12-12): D18 rewrites live in the compiler, not the parser.** `in`/`not in` with an empty list compile to `1 = 0`/`1 = 1`; `=`/`==`/`<>`/`!=` against `Value::Null` compile to `is null`/`is not null`. The node keeps what the user wrote, so a plugin sees the original tree. Rejected: rewriting while parsing (plugins would see a different query than the user wrote).
- **P8 (2026-12-12): the `sql` module ships `raw`, `id`, `ref_`, `table`, `lit`, `val`, and `join`; no template macro yet.** `raw` takes `&'static str` or `AssertSqlSafe<String>` (D15); `lit` inlines only numbers, booleans, and null, as `eb.lit` does (`value-parser.ts:63-71`), because string literals depend on Postgres `standard_conforming_strings`. A `sql!("lower({})", x)` template is Phase 4 work. Rejected: the template macro now (a macro design of its own; the helpers cover this plan's tests).
- **P9 (2026-12-12): tests compare explicit strings through a `test_sql` helper.** It compiles one builder for both dialects and asserts `sql` and `parameters` against expectations written like Kysely's `testSql`, so a port is a mechanical translation. `insta` stays approved for later snapshot needs but is not added here. Rejected: `insta` snapshots (a review step per case for strings that are already known).
- **P10 (2026-12-12): `QueryId` is a `u64` from an atomic counter.** Kysely mints an 8-character random string per root builder (`util/query-id.ts`); Rust needs no object identity, and a counter is cheaper and deterministic in tests.
- **P11 (2026-12-12): items this plan adds end their rustdoc with `Since v0.1.0.`** The last release is 0.0.0, and an `### Added` entry is a minor bump (`ship` skill, "Version").

## Shape and enforcement points

| What | Where | The record |
| --- | --- | --- |
| `Kiseri` + compile-only dialects; `where_expr` naming | `architecture.md`, new D36 and D37 | P1 and P2, with Kysely's forms and the rejected alternatives |
| Builder input carriers (`IntoOperand`, `IntoReference`, `IntoNames`, `IntoRows`, `IntoOrderBy`, `Expression`) | `architecture.md`, D35 | owner-approved carrier traits, with the rejected alternatives |
| Node layout, error riding, compiler-side rewrites | `rust.md`, "Rust code" and "SQL safety" | P3, P5, P7 as contracts for later phases |
| Module map | `shape.md`, "Layout" | the `kiseri` module folders (P4) |
| Public API | rustdoc of every new `pub` item; `README.md` "Planned API" becomes a working example | the first real example, compiled by a doc test |
| User-visible change | `CHANGELOG.md` `[Unreleased]` | the builders and compilers, by crate |
| Roadmap | `roadmap/roadmap-00001-port-phases.md` | Phase 0 `taken (plan-00001)`, then `landed (<commit>)` |

## Execution rules

- **Atomic commit per phase**; each phase names its message. The owner's "continue with phase N" authorizes that phase and its one commit, nothing else.
- **Branch**: `feat/ast-and-compiler`, created from `main` before phase 1; the work reaches `main` through one pull request after phase 8. Release target: v0.1.0.
- **Dependencies**: only `thiserror` is added (approved). Anything else stops the phase and asks.
- **API**: names follow Kysely in snake_case (`rules.md`, "Comments and names"); a name this plan does not list (beyond P2 and `ref_` for the keyword) stops the phase and asks.
- **Comments**: carry a why, never cite this plan or a decision ID.
- **Per-phase validation runs before the phase's commit**: `just verify` plus the phase's own check.
- **Executor**: phases 1 to 6 go to the `executor` agent, one phase per brief; phase 6 may run in two parallel worktrees (select-side and write-side files).
- **E2E**: n/a. Nothing in this plan touches a database or the CLI.

## Phases

1. **Values, errors, compiled query, and the node tree** — `value.rs` (`Value`, `From` impls, P6), `error.rs` (`Error` `#[non_exhaustive]` with the compile variants: `InvalidOperator`, `InvalidReference`, `InvalidAlias`, `EmptySelection`, `EmptyInsert`, `EmptyUpdate`), `CompiledQuery { sql, parameters, query, query_id }`, `QueryId` (P10), the `operation_node/` structs and enums for select, insert, update, delete, references, identifiers, aliases, tables, values, value lists, binary and unary operations, and/or/parens, joins, order by, group by, having, limit, offset, returning, column updates, and raw (P3), plus `OperationNodeTransformer` and `OperationNodeVisitor` traits with default methods that rebuild or walk every kind. `thiserror` joins `[workspace.dependencies]`. Validation: `just verify`; unit tests that an identity `Transformer` returns an equal tree and a counting `Visitor` reaches every node of a select with a join, where, and order by. _Commit: `feat(core): add the value, error, and operation node types`._
2. **Parsers** — `parser/`: table and alias (`"wizard as w"`, any case of `as`, D16), column references (1 to 3 parts), aliased selections (`"h.name as house"`), `Op` with `FromStr` over Kysely's operator list (`operator-node.ts:135`) and `Op::Custom` (D17), order-by direction, and values into `ValueNode`/`ValueListNode`. Each returns `Result`. Validation: table-driven unit tests for every accepted form and every rejected one (`"a.b.c"` as a table, `"a as b as c"`, `"s.t.c.d"`, `"lke"`, `""`), asserting the error variant. _Commit: `feat(core): parse references, aliases, operators, and values`._
3. **Query compiler** — `QueryCompiler` trait (`compile_query(&RootNode, QueryId) -> Result<CompiledQuery>`), `DefaultQueryCompiler` as a visitor with Kysely's hooks (`append_value` / placeholder, identifier wrappers, `sanitize_identifier`, `sanitize_string_literal`, `visit_*` per node), fresh state per call (D13), the D18 rewrites (P7), and the shape checks (P5). `dialect/postgres/` overrides only what Kysely's Postgres compiler does (`$n`, `"` doubled); `dialect/sqlite/` uses `?`. Adapters carry `supports_returning` and `supports_transactional_ddl` as Kysely's do. Validation: compiler unit tests over hand-built trees for each node kind in both dialects, including a hostile identifier (`wizard"; drop table house; --` compiles to one quoted identifier) and an empty `in`. _Commit: `feat(core): compile the node tree to SQLite and Postgres SQL`._
4. **Kiseri entry point and compile-only dialects** — the `Dialect` trait (object-safe, D5) with `create_query_compiler` and `create_adapter`; `PostgresDialect::compile_only()` and `SqliteDialect::compile_only()`; `Kiseri::new(impl Dialect)` holding them behind an `Arc`, `Clone`; `QueryCreator` with `select_from`, `insert_into`, `update_table`, `delete_from` returning empty builders whose `compile()` already works for `select_from("wizard").select_all()`. Validation: a doc test of `Kiseri::new` compiling `select * from "wizard"` in both dialects; `Kiseri` is `Send + Sync + Clone` (a static assertion test). _Commit: `feat(core): add the Kiseri entry point and compile-only dialects`._
5. **Builders, expression builder, sql helpers** — select (`select`, `select_all`, `select_all_from`, `distinct`, `where_`, `where_ref`, `where_expr`, `inner_join`, `left_join`, `right_join`, `full_join`, `cross_join` (the three-argument join forms; the callback form is out of scope), `group_by`, `having`, `having_ref`, `having_expr`, `order_by` with direction, `limit`, `offset`), insert (`values` for one row or many, `columns`, `default_values`, `returning`, `returning_all`), update (`set` for one column or many, `where_*`, `returning*`), delete (`where_*`, `returning*`); `ExpressionBuilder` (`cmp`, `cmp_ref`, `and`, `or`, `not`, `exists`, `ref_`, `val`, `lit`, `select_from` for subqueries, so `in` accepts a subquery); the `sql` module (P8) with `AssertSqlSafe`. Every method takes `self` and returns `Self` (D13). Validation: unit tests per method in both dialects; a compile-fail doc test proving `sql::raw(String)` does not compile; every new public item's rustdoc ends with `Since v0.1.0.` (`rg -c 'Since v0.1.0' crates/kiseri/src` matches the count of `pub` items from `rg -c '^\s*pub (fn|struct|enum|trait|mod|type|const)' crates/kiseri/src`, with `pub(crate)` excluded). _Commit: `feat(core): add the query builders, expression builder, and sql helpers`._
6. **Port Kysely's SQL expectations** — `crates/kiseri/tests/` with a `test_sql` helper (P9) and one file per Kysely test file: `select`, `where`, `join`, `order_by`, `group_by`, `having`, `insert`, `update`, `delete`, `raw_sql`, `sql_injection`, `sanitize_identifiers`. Each case whose builder calls are in this plan's surface is ported with its Postgres and SQLite expectations; names and data follow the sample-data rule (`person` becomes `wizard`, `pet` becomes `spell`, `Arnold` becomes `Harry`). Each file's module doc lists the skipped cases and the feature each waits for. Large verbatim fixtures carry Kysely's MIT notice (`rules.md`, "Licenses"). Where D16 or D18 deliberately differ, the test asserts kiseri's output and names the Kysely difference. Validation: `just test` green; the ported and skipped counts per file sum to Kysely's `testSql(` count for that file (table in the commit body). _Commit: `test(core): port Kysely's expected SQL for SQLite and Postgres`._
7. **Docs sync, ledger close, handover** — `architecture.md` D36 (`Kiseri` with compile-only dialects) and D37 (`*_expr` method pairs); D35 (builder input carriers) lands with phase 5; `rust.md` contracts (P3, P5, P7); `shape.md` module map; `README.md` "Planned API" replaced by a working example kept in sync by a doc test; `CHANGELOG.md` `[Unreleased]` entry; roadmap Phase 0 `landed (<commit>)` and Phase 1 `next`; this plan `done` and moved to `archive/`; `index.md` rows; a handover. Validation: every `file:line` cited in the changed docs resolves (`rg` over the cited paths); `rumdl check .` clean; the README example compiles as a doc test. _Commit: `docs: record the query tree and compiler design`._
8. **Final validation** — the matrix below over the tree as it stands. Validation: all rows green. _Commit: none if green._

## Test matrix

| What | How | Green |
| --- | --- | --- |
| Unit | `cargo nextest run -p kiseri` | parsers, compiler per node kind, builders, transformer and visitor |
| Kysely parity | `cargo nextest run -p kiseri --test '*'` | every ported case, both dialects, SQL text and parameters |
| SQL safety | the `sql_injection` and `sanitize_identifiers` ports plus the hostile-identifier unit test | identifiers quoted and escaped, values bound, `raw(String)` rejected at compile time |
| Doc tests | `cargo test -p kiseri --doc` | README and rustdoc examples compile and pass |
| Lint | `just lint` | 0 warnings; no undocumented `pub` item |
| Full gate | `just verify` | format, check, lint, test, doc, deny all green |
| Features | `just hack` | n/a: this plan adds no feature flag |
| Integration | `just test-sqlite` / `just test-pg` | n/a: no driver yet |
| CLI | `kiseri` against a scratch database | n/a: the CLI is untouched |
| E2E | — | n/a: no I/O in this plan |

### Result (phase 8, 2026-12-12)

| What | Result |
| --- | --- |
| Unit | `cargo nextest run -p kiseri`: 176 passed (unit and parity) |
| Kysely parity | `cargo nextest run -p kiseri --test '*'`: 61 passed, both dialects |
| SQL safety | `sql_injection`, `sanitize_identifiers`, hostile-identifier unit test, and the `compile_fail` doc test pass; the security pass found `Op::Custom(RawNode)` reaching SQL text without `AssertSqlSafe` and two node-level compiler edges, filed as `issues/issue-00001-raw-sql-reachable-without-assert.md` |
| Doc tests | `cargo test -p kiseri --doc`: 13 passed, 1 compile-fail passed |
| Lint | `just lint`: 0 warnings |
| Full gate | `KACHE=false just verify`: format-check, check, lint, test, doc, deny all green |
| Features, Integration, CLI, E2E | n/a, as above |

## Explicitly out of scope

- **Execution** (`Driver`, `Connection`, `Row`, `execute`, transactions, `stream`, cancellation) — Phase 1.
- **Feature-gated `Value` variants** (`Json`, `Uuid`, jiff dates) — Phase 1, with the drivers that bind them (P6).
- **Schema builders and the migrator** — Phase 2.
- **The join callback form** (`innerJoin(table, cb)` with `JoinBuilder` and `on`/`on_ref`/`on_expr`), **many-column `set(obj)`**, and **aliased expressions in `select`** — the callback is roadmap Phase 4 (owner, 2026-12-12); chained `.set()` covers many columns.
- **CTEs, set operations, `on_conflict`, `case`, functions and aggregates, JSON helpers, `merge_into`, the named plugins, the `sql!` template macro** — Phase 4; the `Transformer` trait lands here so those plugins have a seam.
- **The typed layer and `#[derive(FromRow)]`** — `kiseri-macros` comes online in Phase 1 (`FromRow`) and Phase 5 (`Table`).
- **MySQL and MSSQL expectations** in the ported tests — kiseri targets SQLite and Postgres only.
