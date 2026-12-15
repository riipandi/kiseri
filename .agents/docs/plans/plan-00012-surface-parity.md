---
status: proposed
created: 2026-12-15T16:00:00+07:00
updated: 2026-12-15T16:00:00+07:00
phases:
    - id: 1
      title: Aliased expressions in the select list and subqueries as tables
      status: pending
    - id: 2
      title: Join callbacks, lateral joins, update from, delete using
      status: pending
    - id: 3
      title: Functions, aggregates, window functions, and case
      status: pending
    - id: 4
      title: Set operations, CTEs, and insert from a select
      status: pending
    - id: 5
      title: On conflict, SQLite insert actions, distinct on, and row locks
      status: pending
    - id: 6
      title: JSON paths and JSON helpers
      status: pending
    - id: 7
      title: The plugin trait and the built-in plugins
      status: pending
    - id: 8
      title: Merge into (Postgres)
      status: pending
    - id: 9
      title: Docsite sync
      status: pending
    - id: 10
      title: Agent docs sync and ledger close
      status: pending
    - id: 11
      title: Final validation
      status: pending
---

# Surface parity with Kysely (roadmap Phase 4)

## Objective

Bring the untyped query builder up to Kysely's everyday surface. The roadmap lists these items for Phase 4:

- the join callback form;
- CTEs;
- set operations;
- `on_conflict`;
- `case`;
- functions and window functions;
- JSON helpers;
- the plugins (WithSchema, HandleEmptyInLists, ParseJSONResults, DeduplicateJoins, CamelCase);
- `merge_into`.

This plan delivers those items. It also adds the small pieces they depend on, which are aliased expressions and subqueries as tables, and the cheap items next to them (Q7).

Each code phase follows the same pattern. It adds operation nodes, builder methods, and compiler visits in `kiseri`, plus any dialect overrides in `kiseri-postgres` and `kiseri-sqlite`. It ports Kysely's SQL tests for both dialects and adds a conformance case for every item that runs on both databases.

The Kysely facts behind this plan are in `research/kysely-surface-parity.md`, read at the pinned commit. Phase 5 of the roadmap (the typed layer) stays out.

## Current state (verified in the tree, 2026-12-15, `main` at `8d0adbd`)

- **Select list.** `select` takes `IntoNames`, which is strings only (`crates/kiseri/src/parser/reference_parser.rs:118`). `"a as b"` and `"t.c"` parse (`parser/mod.rs:29`). `SelectionNodeChild` has four variants: Reference, Column, Alias, and SelectAll (`operation_node/selection_node.rs:18`). A select list cannot hold an expression, a subquery, a function, or raw SQL. `tests/select.rs:1-10` lists these gaps as skipped.
- **Expressions.** `Expression` exposes no `pub fn` (`expression/expression.rs:14`). The `ExpressionBuilder` methods are `cmp`, `cmp_ref`, `and`, `or`, `not`, `exists`, `ref_`, `val`, `lit`, and `select_from` (`expression/expression_builder.rs:56-132`). A subquery is `ExpressionNode::SelectQuery` (`operation_node/expression_node.rs:47`), and it is accepted only where an `IntoReference` or `IntoOperand` is expected.
- **Joins.** `inner_join`, `left_join`, `right_join`, and `full_join` take `(table: &str, lhs, rhs)`, and `cross_join` takes `(table)` (`query_builder/select_query_builder.rs:142-170`). That gives one equality per join, a limit stated on `docsite/docs/0.x/guide/limitations.md:26`.
- **Nodes.** `ExpressionNode` has 19 variants and `RootNode` has 10 (Select, Insert, Update, Delete, Raw, and five schema nodes) (`operation_node/root_node.rs:12`).
- **Inserts.** `InsertQueryNode` holds into, columns, values, returning, and default_values (`operation_node/insert_query_node.rs:9-19`). There is no conflict clause, no `or` action, and no source query.
- **Plugins.** `OperationNodeTransformer` and `OperationNodeVisitor` are public (`operation_node/mod.rs:108`). The executor and `Kiseri` have no plugin hook (`kiseri.rs:1` says "without plugins"). `compile` calls the compiler directly (`query_builder/mod.rs:49-54`). The docsite plugins page carries a "Planned" warning (`guide/plugins.md:6-8`).
- **Compilers.** Postgres overrides identifier and string-literal handling. SQLite overrides the placeholder, `autoincrement`, and the default insert value (`crates/kiseri-postgres/src/dialect/postgres_query_compiler.rs`, `crates/kiseri-sqlite/src/dialect/sqlite_query_compiler.rs`).
- **Tests.** SQL expectation tests live in `crates/kiseri/tests/*.rs`, using `test_sql`, `test_sql_postgres`, `test_sql_sqlite`, and `test_error` (`tests/common/mod.rs:38-54`). Each file's header carries a Kysely port count.

## Decisions

These follow Kysely unless a pick below says otherwise. Every difference gets a K-row in the commit that lands it.

- **S1: names.** A Kysely name keeps its snake_case form. When it is a Rust keyword, it takes a trailing underscore, following the `ref_` precedent. Examples:
  - `as` becomes `as_`;
  - `fn` becomes `fn_`;
  - `else` becomes `else_`;
  - `union`, `except`, `with`, `on`, and `case` stay as they are, because they are not reserved in Rust 2024.

  A method that takes a closure in place of fixed arguments gets the `_expr` suffix (`and_where_expr`, `having_expr`, `set_expr`) or the form the pick names (Q1, Q2).

- **S2: expressions become first-class in the places Kysely allows them.**
  - `Expression` gains `as_(alias) -> AliasedExpression`.
  - The select list accepts aliased expressions through `select_expr(|eb| [...])`.
  - A table position (from, join, using) accepts an aliased subquery.
  - `SelectionNodeChild` gains an expression variant, or reuses `AliasNode`, which already wraps an `ExpressionNode`.

- **S3: errors stay at compile time (K4).** A misuse is returned by `compile()`:
  - a dialect that cannot run a clause (Q4);
  - an update join without a `from`;
  - `on_conflict` with no action;
  - `case` with no `when`;
  - a merge with no `when`.

- **S4: dialect-specific features live on the shared builders.** Examples are `lateral`, `distinct_on`, the row locks, `merge_into`, and SQLite's `or_*` actions. The dialect's compiler rejects what its database cannot run (Q4).

- **S5: plugins are synchronous** (Q5). `transform_query` takes and returns a `RootNode` and may not change its kind. `transform_result` takes and returns a `QueryResult`. Plugins run in registration order for both hooks, as in Kysely. The executor applies them before compiling and after executing, so a builder's `compile()` shows the transformed SQL only when it is built from a `Kiseri` that carries plugins.

- **S6: tests.**
  - Every new clause gets SQL and parameter tests for both dialects, ported from the Kysely test named in the research file, and each port count is updated.
  - Every item that runs on both databases gets a conformance case.
  - Postgres-only items get a test in `crates/kiseri-postgres/tests/`.
  - Each phase runs `just test-sqlite` and `just test-pg`.

## Open picks (the owner decides before execution)

Each pick lists its options. The recommended option is marked.

- **Q1: the name of the join callback form.** A wrong pick means a public rename later.
  1. `inner_join_on(table, |join| join.on_ref(..).on(..))`, and likewise `left_join_on`, `right_join_on`, `full_join_on`. It reads as "join, on these conditions." **Recommended:** it keeps the three-argument `inner_join` as the short form and says what the closure builds.
  2. `inner_join_expr(table, |join| ...)`, to match `and_where_expr`. The closure builds a join, not an expression, so the suffix misleads.
  3. Replace the three-argument form with a single `inner_join(table, impl IntoJoinCondition)`, where a tuple or a closure is accepted. This means one name, but it breaks every existing call and needs a trait.
- **Q2: the entry point for functions.**
  1. `eb.fn_()` returns a function module with `count`, `sum`, `avg`, `min`, `max`, `count_all`, `coalesce`, `agg(name, args)`, and `call(name, args)`. **Recommended:** it is the Kysely shape under rule S1.
  2. Put the aggregates directly on the builder (`eb.count(..)`, `eb.func(name, args)`). This is shorter, but it puts 9 more methods on `ExpressionBuilder` and adds a name Kysely does not use.
- **Q3: the CTE entry point.**
  1. `kiseri.with("name", |db| db.select_from(..))` and `with_recursive(..)` return a `QueryCreator` that carries the `with` clause. The name may hold a column list (`"arnold(id, first_name)"`), as in Kysely. `with_materialized` and `with_not_materialized` replace the name callback. Any `with_recursive` sets `recursive`, which differs from Kysely's trap (K-row). **Recommended.**
  2. The same, but copy Kysely's trap: `recursive` is set only when it is the first CTE.
- **Q4: SQL a dialect cannot run.**
  1. The dialect's compiler returns an error from `compile()` that names the clause and the dialect. Examples are SQLite with `lateral`, `distinct on`, `for update`, `merge`, or `on constraint`, and Postgres with `or ignore`. **Recommended:** errors are collected at compile time (K4), and nothing reaches the database that cannot run there.
  2. Emit the SQL as Kysely does and let the database fail.
- **Q5: the plugin hooks.**
  1. A synchronous `Plugin` trait (`transform_query`, `transform_result`), registered with `Kiseri::with_plugin(impl Plugin)`. `with_schema(schema)` puts a `WithSchema` plugin first. **Recommended:** a result transform rewrites values in memory, and nothing in it needs to await.
  2. An async `transform_result` (a `BoxFuture`), which costs a boxed future per query for every user.
- **Q6: which built-in plugins to ship.**
  1. `WithSchema`, `CamelCase` (identifiers to snake_case, result columns to camelCase), `ParseJsonResults` (behind the `json` feature; it turns text that looks like JSON into `Value::Json`), and `DeduplicateJoins`. HandleEmptyInLists is skipped, because the compiler already writes `1 = 0` and `1 = 1` (K7); a K-row says so. **Recommended.**
  2. All five, with `HandleEmptyInLists` as a no-op that keeps Kysely's name.
- **Q7: the small items next to Phase 4.**
  1. Add the items the phases need, or that cost a few lines next to them:
     - `eb.parens`, `eb.between`, `eb.cast`, and `select_no_from`;
     - insert from a select;
     - `update … from` and `delete … using`;
     - `distinct_on`;
     - the row locks (`for_update`, `for_share`, `for_no_key_update`, `for_key_share`, `skip_locked`, `no_wait`).

     Leave out `explain`, `modify_front`, `modify_end`, `$if` and `$call` (Rust has `if` and plain functions), `top`, `fetch`, `ImmediateValuePlugin`, and `SafeNullComparisonPlugin`. **Recommended.**

  2. Only the roadmap list. The CTE tests then cannot insert from a select, and the join tests cannot select from a subquery.
- **Q8: how the work ships.**
  1. One branch (`feat/surface-parity`) with one pull request per phase, each merged once CI is green, so `main` stays releasable and each review is one feature. **Recommended:** eight code phases on one branch make a pull request too large to review.
  2. One branch and one pull request for every phase, merged at the end.

## Execution rules

- Each phase is one atomic commit, with the message its heading names. It includes:
  - its K-rows in `architecture.md`;
  - its docs (`docsite/docs/0.x/guide/query-builder.md` or a subpage, and the release notes `## Unreleased`);
  - its tests.

  Phase 9 sweeps whatever is left.

- The release is `Since v0.1.0.` on every new public item.

- **Dependencies.** None. If a phase seems to need a crate (an inflector for `CamelCase`, for example), stop and ask. Case conversion is written in the crate.

- **Public API.** Every new `pub` item is named in this plan's phase, following the picks. Any other public change: stop and ask.

- **Validation.** Run these before each code commit:
  - `just verify`;
  - `just hack`;
  - `just test-sqlite`;
  - `just test-pg` (three runs for phase 7, because the executor hook changes).

  Run `rust-verify-harden` before each code phase is claimed done. Run `security-review` on phases 1, 6, and 7, because aliases, JSON path members, and schema names reach identifier quoting.

- **SQL safety.** An alias, a CTE name, a schema from `WithSchema`, a JSON member, and a function name are identifiers or quoted literals, never raw text:
  - A function name is checked against `[A-Za-z_][A-Za-z0-9_]*` (optionally with a schema), and any other name is an error.
  - A JSON member is escaped as a string literal per dialect.

## Phases

1. **Aliased expressions in the select list and subqueries as tables.** This phase adds:
   - `Expression::as_`, `AliasedExpression`, and `select_expr`;
   - an aliased subquery in `select_from`, joins, and `select_expr`;
   - `eb.parens`, `eb.between`, `eb.cast` (the data type goes through the existing strict data-type parser), and `select_no_from` (Q7).

   Tests: `select.test.ts:314`, `:946`, and the alias cases. Commit: `feat(core): aliased expressions in the select list and subqueries as tables`.

2. **Join callbacks, lateral joins, update from, delete using.** This phase adds:
   - the Q1 form with `JoinBuilder` (`on`, `on_ref`, `on_true`, and `on_expr`, the `_expr` form for a closure over `ExpressionBuilder`);
   - `inner_join_lateral`, `left_join_lateral`, and `cross_join_lateral` (rejected on SQLite, Q4);
   - `update_table(..).from(..)` with joins;
   - `delete_from(..).using(..)` with joins.

   The `limitations.md:26` line goes. Tests: `join.test.ts:225`, `:112`, `:753`, and the `update.test.ts` and `delete.test.ts` cases. Commit: `feat(core): join conditions in a callback, lateral joins, update from, and delete using`.

3. **Functions, aggregates, window functions, and case.** This phase adds:
   - the Q2 entry point;
   - `AggregateFunctionBuilder` (`distinct`, `order_by`, `filter_where`, `filter_where_ref`, `over(|ob| ob.partition_by(..).order_by(..))`, `as_`);
   - `within_group_order_by`;
   - `eb.case()` with `when`, `when_ref`, `then`, `then_ref`, `else_`, `else_ref`, `end`, and `end_case`. Numbers, booleans, and null in `then` and `else` are inlined as in Kysely.

   Tests: `aggregate-function.test.ts:92`, `:330`, `:665`, `:1036`; `case.test.ts:34`, `:97`, `:228`, `:355`; `where.test.ts:661`. Commit: `feat(core): functions, aggregates, window functions, and case`.

4. **Set operations, CTEs, and insert from a select.** This phase adds:
   - `union`, `union_all`, `intersect`, `intersect_all`, `except`, and `except_all` (the `all` forms of intersect and except are rejected on SQLite, Q4);
   - the Q3 CTE entry point on select, insert, update, and delete;
   - `insert_into(..).columns(..).expression(select)`.

   Tests: `set-operation.test.ts:35`, `:115`, `:238`, `:321`; `with.test.ts:37`, `:206`, `:240`, `:308`, `:366`; `insert.test.ts:188`. A conformance case for a recursive CTE runs on both databases. Commit: `feat(core): set operations, common table expressions, and insert from a select`.

5. **On conflict, SQLite insert actions, distinct on, and row locks.** This phase adds:
   - `on_conflict(|oc| ..)` with `column`, `columns`, `constraint`, `expression`, `and_where` / `and_where_ref` on the index, `do_nothing`, and `do_update_set` with `and_where` on the update. `excluded.<column>` is reached through `eb.ref_("excluded.name")`.
   - `or_ignore`, `or_replace`, `or_abort`, `or_fail`, `or_rollback`, and `replace_into` (SQLite only, Q4);
   - `distinct_on` and the row locks (Postgres only, Q4).

   Tests: `insert.test.ts:401`, `:449`, `:531`, `:631`, `:335`; `select.test.ts:800`; a conformance upsert on both databases. Commit: `feat(core): on conflict, SQLite insert actions, distinct on, and row locks`.

6. **JSON paths and JSON helpers.** This phase adds:
   - `eb.ref_json(column)`, which returns a path builder with `key`, `at`, and the operator picked by `arrow()` / `arrow2()` (operator chain) or `path()` / `path_text()` (the `$` path, SQLite only, Q4). The names are settled in the phase with the owner if any feels wrong.
   - `json_array_from`, `json_object_from`, and `json_build_object` as functions in `kiseri_postgres::helpers` and `kiseri_sqlite::helpers`. The SQLite versions read the subquery's selections and fail on `select_all`, as Kysely does.

   Tests: `json-traversal.test.ts:41`, `:99`, `:317`, `:423`, `:481`, `:614`, and a conformance case that reads nested rows through each dialect's helper. Commit: `feat(core): JSON paths and JSON helpers`.

7. **The plugin trait and the built-in plugins.** This phase adds:
   - the Q5 trait and the executor hook;
   - `Kiseri::with_plugin`, `Kiseri::with_schema`, and a way to drop plugins (`without_plugins`);
   - the Q6 plugins.

   A nested builder made from a plugin-bearing `Kiseri` is transformed once; this is tested as Kysely does at `camel-case.test.ts:318`. Tests: the WithSchema shapes, camelCase both ways (identifiers and result columns), JSON parsing on SQLite, deduplicated joins, and the registration order. Commit: `feat(core): plugins, with WithSchema, CamelCase, ParseJsonResults, and DeduplicateJoins`.

8. **Merge into (Postgres).** This phase adds:
   - `merge_into(table).using(..)`;
   - `when_matched`, `when_matched_and`, `when_matched_and_ref`, the `when_not_matched` forms, and `when_not_matched_by_source` (needs Postgres 17; the test container runs 18);
   - `then_delete`, `then_do_nothing`, `then_update_set`, and `then_insert_values`;
   - `returning`.

   SQLite rejects it at compile time (Q4). Tests: `merge.test.ts:39`, `:226`, `:316`, `:513`, `:989`, `:1165`, and a Postgres execution test. Commit: `feat(core): merge into on Postgres`.

9. **Docsite sync.** This phase updates:
   - the query builder guide, split into subpages (joins, expressions and functions, set operations and CTEs, inserts and upserts, JSON);
   - the Plugins page, which drops its "Planned" warning and documents the built-ins;
   - the Limitations page and the Roadmap page;
   - the comparison pages that list these features;
   - `llms.txt`, which is checked to cover the new pages;
   - the release notes `## Unreleased`.

   Every changed snippet is run. Validation: `just docsite-build` and `rumdl check .`. Commit: `docs: the full query surface in the guide`.

10. **Agent docs sync and ledger close.** This phase updates:
    - `architecture.md`: the D entry for S1 to S6 and the picks, the K-rows checked, and the line 19 note "plugins not yet" updated;
    - `roadmap-00001` Phase 4 set to landed;
    - `shape.md`, `rust.md`, `crates/AGENTS.md`, and the index;
    - the plan, moved to `archive/`;
    - a handover.

    Commit: `docs: record surface parity and close plan-00012`.

11. **Final validation.** Run `just verify`, `just hack`, `just test-sqlite`, `just test-pg` three times, the docsite build, and a live CLI run (`sql` with a CTE and a window function against both databases). Commit: none if green.

## Explicitly out of scope

- The typed layer (roadmap Phase 5) and `kiseri codegen`.
- MySQL and MSSQL forms (`on duplicate key update`, `top`, `output`, `apply` joins).
- `explain`, `modify_front`, `modify_end`, `$if`, and `$call` (Q7).
- A window frame clause (`rows between …`). Kysely has none, so `sql::raw` covers it.
- Dynamic references (`db.dynamic`).
