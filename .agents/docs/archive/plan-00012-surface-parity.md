---
status: done
created: 2026-12-15T16:00:00+07:00
updated: 2026-12-16T14:06:38+07:00
phases:
    - id: 1
      title: Aliased expressions in the select list and subqueries as tables
      status: committed
      note: "Landed as cc407b5 on feat/surface-parity (PR #41). Adds Expression::as_, SelectQueryBuilder::as_, AliasedExpression, IntoTable, select_expr, select_no_from, eb.parens, eb.between, eb.between_symmetric, eb.cast, CastNode, Op::Between and Op::BetweenSymmetric; K74 to K77. Ported 4 select, 2 join, 4 group-by, and 1 where case; 2 conformance cases (89 now). between symmetric on SQLite is written as is (open question to the owner)."
    - id: 2
      title: Join callbacks, lateral joins, update from, delete using
      status: committed
      note: "Landed as cc407b5 on feat/surface-parity (PR #41). Adds JoinBuilder (on, on_ref, on_expr, on_true), inner_join_on, left_join_on, right_join_on, full_join_on, inner_join_lateral, left_join_lateral, cross_join_lateral, UpdateQueryBuilder::from, DeleteQueryBuilder::using, the join methods on the update and delete builders, UsingNode, three lateral JoinType variants, Clause with DefaultQueryCompiler::check_clause (the Q4 hook), Error::InvalidJoin and Error::UnsupportedClause; K78 to K81. SQLite refuses lateral joins, between symmetric (resolves the phase 1 question), and delete using (SQLite has no using in a delete, checked with sqlite3). Ported 8 join, 2 update, and 6 delete cases; 2 conformance cases (91 now) and 2 Postgres-only tests."
    - id: 3
      title: Functions, aggregates, window functions, and case
      status: committed
      note: "Landed as cc407b5 on feat/surface-parity (PR #41). Adds ExpressionBuilder::fn_ and QueryCreator::fn_ (FunctionModule: call, agg, count, sum, avg, min, max, count_all, count_all_from, coalesce), AggregateFunctionBuilder (distinct, order_by, within_group_order_by, filter_where, filter_where_ref, filter_where_expr, over, as_), OverBuilder, IntoArguments, eb.case and eb.case_value with typed states (CaseBuilder, CaseThenBuilder, CaseWhenBuilder, CaseEndBuilder, SearchedCase, SimpleCase), the FunctionNode, AggregateFunctionNode, OverNode, PartitionByNode, PartitionByItemNode, CaseNode, and WhenNode nodes, Error::InvalidFunctionName and Error::InvalidCase, and Clause::WithinGroup and Clause::TableWildcardArgument (SQLite refuses both); K82 to K86. The function name is checked in the compiler. Ported 19 aggregate-function, 9 case, 3 coalesce, 2 having, 3 select, 3 where, and 1 order-by case; 3 conformance cases (94 now), 1 Postgres-only and 2 SQLite-only tests. QueryCreator::fn_ is an addition the plan did not name (Kysely's db.fn); open question to the owner."
    - id: 4
      title: Set operations, CTEs, and insert from a select
      status: committed
      note: "Landed as cc407b5 on feat/surface-parity (PR #41). Adds union, union_all, intersect, intersect_all, except, and except_all on the select builder (operands through the new IntoSetOperands trait: a query, an expression, an array or Vec, or a closure over the expression builder), From<SelectQueryBuilder> for Expression, QueryCreator::with, with_recursive, with_materialized, and with_not_materialized (a creator that carries the with clause, which select, insert, update, and delete start with), InsertQueryBuilder::expression, the nodes SetOperationNode, WithNode, CommonTableExpressionNode, and CommonTableExpressionNameNode, and Clause::IntersectAll, ExceptAll, and ParenthesizedSetOperand (SQLite refuses all three, checked with sqlite3 3.54; materialized runs on SQLite); K87 to K89. Ported 11 set-operation (plus 2 own), 8 with (plus 6 own), and 1 insert case; 3 conformance cases (97 now), 1 Postgres-only and 1 SQLite-only test. A CTE body is a select (insert, update, or delete bodies are skipped); a closure operand needs its parameter typed (open question to the owner)."
    - id: 5
      title: On conflict, SQLite insert actions, distinct on, and row locks
      status: committed
      note: "Landed as cc407b5 on feat/surface-parity (PR #41). Adds InsertQueryBuilder::on_conflict with one public OnConflictBuilder (column, columns, constraint, expression, do_nothing, do_update_set with set and set_expr, and_where, and_where_ref, and_where_expr), or_abort, or_fail, or_ignore, or_replace, or_rollback, QueryCreator::replace_into, SelectQueryBuilder::distinct_on, for_update, for_share, for_no_key_update, for_key_share, skip_locked, no_wait, the nodes OnConflictNode and OrActionNode, six SelectModifier variants, Error::InvalidOnConflict, and Clause::OnConstraint, InsertOrAction, ReplaceInto, DistinctOn, and RowLock (SQLite refuses OnConstraint, DistinctOn, and RowLock; the Postgres compiler now overrides check_clause and refuses InsertOrAction and ReplaceInto); K90 to K92. Ported 6 insert and 8 select cases (plus own), 1 conformance case (98 now), 1 Postgres-only and 1 SQLite-only test. OnConflictBuilder is one builder (not Kysely's typed states) so compile() reports a missing action; do_update_set() is a marker followed by set or set_expr; the row locks have no of list (open questions to the owner)."
    - id: 6
      title: JSON paths and JSON helpers
      status: committed
      note: "Landed as cc407b5 on feat/surface-parity (PR #41). Adds ExpressionBuilder::ref_json(column, JsonOp), JsonOp (Arrow, ArrowText, ArrowPath, ArrowTextPath), JsonPathBuilder (key, at, at_from_end, as_; IntoReference, IntoOperand, From for Expression), Expression::to_operation_node (owner pick, mirrors Kysely's toOperationNode), the nodes JsonReferenceNode, JsonTraversal, JsonPathNode, JsonPathLegNode, JsonPathLegKind, and JsonOperatorChainNode, DefaultQueryCompiler::sanitize_json_path_member (escapes the quote, double quote, and backslash in every compiler), Clause::JsonPath (the Postgres compiler refuses the path forms), and kiseri_postgres::helpers and kiseri_sqlite::helpers (json_array_from, json_object_from, json_build_object); K93 and K94. Ported 16 json-traversal cases (plus own); no conformance case, because the helpers live in the dialect crates, so each driver has its own tests (6 more SQLite-only and 5 more Postgres-only). The SQLite json_array_from and json_object_from return Result<Expression>; keys are bound, not written; no standalone json path, no at(last), and no closure order_by (open questions to the owner)."
    - id: 7
      title: The plugin trait and the built-in plugins
      status: committed
      note: "Landed as cc407b5 on feat/surface-parity (PR #41). Adds kiseri::plugin with Plugin (transform_query and transform_result, both defaulting to the identity, synchronous, &self), WithSchema, CamelCase (upper_case, underscore_before_digits, underscore_between_uppercase_letters, maintain_nested_object_keys), DeduplicateJoins, and ParseJsonResults (feature json); Kiseri::with_plugin, with_schema, and without_plugins (each takes &self and returns a new instance); Display for QueryId (RI-5, roadmap entry landed); the crate-private select_query_children, insert_query_children, update_query_children, and delete_query_children in the transformer module; K95 to K99. Plugins run in QueryContext::compile and, for results, in QueryContext::run and each stream chunk; the introspector and the migrator's own table statements run with no plugins. Ported 16 with-schema, 4 deduplicate-joins, and 4 camel-case cases (plus 7 own; phase 8 added the merge case of each of the two plugins), 9 executor tests, 1 conformance case (99 now), 1 SQLite-only test. Open questions to the owner: the root-node kind is not checked (an error needs a new Error variant); CamelCase and ParseJsonResults carry Kysely's options only in part."

    - id: 8
      title: Merge into (Postgres)
      status: committed
      note: "Landed as one commit on feat/surface-parity (PR #41). Adds merge_into on db and trx, and the states MergeQueryBuilder (using, using_on), WheneableMergeQueryBuilder (when_matched, when_not_matched, and when_not_matched_by_source, each with _and, _and_ref, and _and_expr; returning, returning_all, execute, execute_result, compile), MatchedThenableMergeQueryBuilder (then_delete, then_do_nothing, then_update_set), NotMatchedThenableMergeQueryBuilder (then_do_nothing, then_insert_values), MergeSetBuilder (set, set_expr), and MergeResult; the nodes MergeQueryNode, MergeWhenNode, MergeMatch, and MergeAction, with RootNode::Merge, JoinType::Using, and the transformer and visitor methods; Clause::MergeInto (refused by the SQLite compiler); Error::InvalidMerge; returning_expr on the insert, update, delete, and merge builders (needed for the merge_action() case, merge.test.ts:1165); K100 to K103. Ported the cases at merge.test.ts:39, 226, 316, 513, 989, and 1165 (27 in crates/kiseri/tests/merge.rs plus the merge case of with-schema and camel-case), and 3 Postgres execution tests. Open questions to the owner: then_update and then_insert (a builder in the callback), modifyEnd, top, and output are not built (K100); the set closure form replaces Kysely's object form."

    - id: 9
      title: Transaction settings on the closure form
      status: committed
      note: "Landed as one commit on feat/surface-parity (PR #41). Kiseri::transaction() now takes no argument and returns a TransactionBuilder (set_isolation_level, set_access_mode, execute(callback)); the closure form transaction(callback) is removed, and every call site moved (tests, conformance cases, examples, the docsite pages, and the homepage snippet). New tests: the begin command carries the settings (core), one conformance case for the closure form (100 cases now), a Postgres test of each isolation level and access mode through show (current_setting) with the refused write and the refused snapshot level, and a SQLite test that every level and mode is ignored. RI-1 landed; no new K-row (the shape now matches Kysely's)."

    - id: 10
      title: Docsite sync
      status: committed
      note: "Landed as one commit on feat/surface-parity (PR #41). Phases 1 to 9 had already updated the query builder, plugins, limitations, errors, dialect, transactions, and release notes pages; this phase checked each against the tree and fixed what was left: the roadmap page (step 5 landed), the homepage status list (a Works row for the query surface and one for plugins, Planned drops the wider surface), the SeaQuery comparison text that still planned plugins, `MergeInto` in the SQLite refusal list of the dialect page, three missing rows of the errors page (InvalidDataType, InvalidColumnDefinition, Migration), the release notes count (135) and highlight, and the Postgres minimum versions of merge (15 for merge and then_do_nothing; 17 for when_not_matched_by_source, returning, and merge_action()) on the query builder, limitations, and release notes pages. The query builder guide stays one page (no subpages), so no URL moved; no Rust snippet was added or changed. rumdl and `just docsite-build` are clean."

    - id: 11
      title: Agent docs sync and ledger close
      status: committed
      note: "Landed as one commit on feat/surface-parity (PR #41). architecture.md: K1 to K103 are contiguous (checked), the owner-accepted gaps are marked in K93 (no db.ref_json), K95 (the root-node kind is not checked), K98 and K99 (partial plugin options), K100 (then_update, then_insert, modifyEnd, top, output), and K103 (returning_expr stays public); D69 records S1 to S6, Q1 to Q9, and the accepted gaps; D6 shows transaction().execute. index.md: K1 to K103, D1 to D69, the plan row, the roadmap row. shape.md: counts checked against the runs (100 conformance cases in 34, 16, 15, 6, 4, and 25; 35 SQLite-only and 57 Postgres-only tests). rust.md: SQL safety lists the function-name and JSON-member gates and the clause refusal. roadmap-00001: Phase 4 landed; RI-1 and RI-5 were already landed. The plan moves to archive/ and the handover is written in phase 12, which closes the ledger."

    - id: 12
      title: Final validation
      status: committed
      note: "Green on the tree of ddf964c (phases 10 and 11 changed docs only). `just verify`: 1017 nextest tests passed, doc tests, rustdoc, and `cargo deny` clean. `just hack`: every feature of every crate, 6342 tests passed. `just test-sqlite`: 19 unit, 103 conformance, 35 SQLite-only tests. `just test-pg` against the Postgres 18 container: 478 tests passed, among them 206 conformance runs (tokio and smol) and 57 Postgres-only tests. `rust-verify-harden` found no unwrap, expect, unsafe, or spawn in non-test code of the diff. `security-review` over main..HEAD found nothing above INFO: the function name is checked (`is_function_name`), a JSON path member goes through `sanitize_json_path_member` and an array step through `sanitize_string_literal`, every merge, on-conflict, CTE, and schema name is an identifier node, the SQLite JSON helpers bind their keys and quote their columns, and the plugins rewrite identifiers only. No dependency changed. The docsite build and rumdl are clean. PR #41 is marked ready for review; merging waits for the owner. The plan moved to archive/ and handover-00011 was written."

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

The Kysely facts behind this plan are in `research/kysely-surface-parity.md`, read at the pinned commit. Two parked roadmap items join it (owner, 2026-12-15): RI-5 (`Display` for `QueryId`, which plugins and logs show) in phase 7, and RI-1 (transaction settings on the closure form) as phase 9. Phase 5 of the roadmap (the typed layer) stays out.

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

## Owner picks (decided 2026-12-15)

The owner picked these through the questionnaire on 2026-12-15 (Q9 and RI-5 the same day). The owner approved phase 1 on 2026-12-15; each later phase waits for the owner's word.

- **Q1: the join callback form is `inner_join_on(table, |join| join.on_ref(..).on(..))`.** `left_join_on`, `right_join_on`, and `full_join_on` follow the same shape. The three-argument `inner_join` stays as the short form.
  - Rejected: `inner_join_expr`, because the closure builds a join, not an expression.
  - Rejected: one `inner_join` taking `impl IntoJoinCondition`, because it breaks every existing call.

- **Q2: functions come from `eb.fn_()`.** It returns a function module with `count`, `sum`, `avg`, `min`, `max`, `count_all`, `coalesce`, `agg(name, args)`, and `call(name, args)`, which is Kysely's shape under rule S1.
  - Rejected: the aggregates directly on `ExpressionBuilder`.

- **Q3: `with` and `with_recursive` return a `QueryCreator` that carries the `with` clause.**
  - The name may hold a column list (`"arnold(id, first_name)"`).
  - `with_materialized` and `with_not_materialized` replace Kysely's name callback.
  - Any `with_recursive` sets `recursive`, which differs from Kysely's trap and gets a K-row.
  - Rejected: copying the trap.

- **Q4: a clause the dialect cannot run fails `compile()`.** The error names the clause and the dialect. Examples on SQLite: `lateral`, `distinct on`, the row locks, `merge`, `on constraint`, `intersect all`, `except all`, and the `->$` paths. Example on Postgres: the `or` actions.
  - Rejected: emitting the SQL as Kysely does.

- **Q5: the `Plugin` trait is synchronous** (`transform_query`, `transform_result`).
  - It is registered with `Kiseri::with_plugin(impl Plugin)`.
  - `with_schema(schema)` puts a `WithSchema` plugin first.
  - Rejected: an async `transform_result`.

- **Q6: four built-in plugins ship: `WithSchema`, `CamelCase`, `ParseJsonResults` (behind `json`), and `DeduplicateJoins`.** HandleEmptyInLists is skipped because the compiler already writes `1 = 0` and `1 = 1` (K7). A K-row records that.
  - Rejected: a no-op `HandleEmptyInLists`.

- **Q7: the small items are in.**
  - `eb.parens`, `eb.between`, `eb.cast`, and `select_no_from`;
  - insert from a select;
  - `update … from` and `delete … using`;
  - `distinct_on`;
  - the row locks (`for_update`, `for_share`, `for_no_key_update`, `for_key_share`, `skip_locked`, `no_wait`).

  Left out: `explain`, `modify_front`, `modify_end`, `$if`, `$call`, `top`, `fetch`, `ImmediateValuePlugin`, and `SafeNullComparisonPlugin`.
  - Rejected: the roadmap list only.

- **Q8: one branch (`feat/surface-parity`) and one pull request (this plan's) for every phase, merged at the end.**
  - Rejected: one pull request per phase.

- **Q9 (RI-1): the closure form becomes a builder, as in Kysely.** `kiseri.transaction()` returns a `TransactionBuilder` with `set_isolation_level` and `set_access_mode` (the names `start_transaction()`'s builder already uses, `crates/kiseri/src/transaction.rs:201`, `:209`), and `.execute(|tx| …)` runs the callback. The current `kiseri.transaction(|tx| …)` (`transaction.rs:101`) becomes `kiseri.transaction().execute(|tx| …)` with no shim; every call site (34 in 18 files across crates, examples, and the docsite) moves in the same commit. Rejected: a second method `transaction_with(settings, |tx| …)`.

- **RI-5: `QueryId` implements `Display`** (the number), and the `tracing` event writes it through `Display` (`crates/kiseri/src/query_log.rs:73`). It lands in phase 7, where plugins receive the id.

## Execution rules

- Every phase is committed and pushed to `feat/surface-parity` and this plan's pull request (Q8), which is merged after phase 12 on the owner's word. Each phase is one atomic commit, with the message its heading names. It includes:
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

   The `limitations.md:26` line goes. Tests: `join.test.ts:225`, `:753`, and the `update.test.ts` and `delete.test.ts` cases (the two subquery joins, `:112` and `:465`, landed in phase 1). Commit: `feat(core): join conditions in a callback, lateral joins, update from, and delete using`.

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
   - `eb.ref_json(column, JsonOp)`, which returns a path builder with `key`, `at`, and `at_from_end`; `JsonOp` is `Arrow`, `ArrowText`, `ArrowPath`, or `ArrowTextPath` (`->`, `->>`, `->$`, `->>$`; the `$` path forms are SQLite only, so Postgres refuses them with `Clause::JsonPath`, Q4). The owner picked the operator-first shape on 2026-12-16.
   - `json_array_from`, `json_object_from`, and `json_build_object` as functions in `kiseri_postgres::helpers` and `kiseri_sqlite::helpers`. The SQLite versions read the subquery's selections and fail on `select_all`, as Kysely does.

   Tests: `json-traversal.test.ts:41`, `:99`, `:317`, `:423`, `:481`, `:614`, and a conformance case that reads nested rows through each dialect's helper. Commit: `feat(core): JSON paths and JSON helpers`.

7. **The plugin trait and the built-in plugins.** This phase adds:
   - the Q5 trait and the executor hook;
   - `Kiseri::with_plugin`, `Kiseri::with_schema`, and a way to drop plugins (`without_plugins`);
   - the Q6 plugins;
   - `Display` for `QueryId` (RI-5), used by the `tracing` event.

   A nested builder made from a plugin-bearing `Kiseri` is transformed once; this is tested as Kysely does at `camel-case.test.ts:318`. Tests: the WithSchema shapes, camelCase both ways (identifiers and result columns), JSON parsing on SQLite, deduplicated joins, and the registration order. Commit: `feat(core): plugins, with WithSchema, CamelCase, ParseJsonResults, and DeduplicateJoins`.

8. **Merge into (Postgres).** This phase adds:
   - `merge_into(table).using(..)`;
   - `when_matched`, `when_matched_and`, `when_matched_and_ref`, the `when_not_matched` forms, and `when_not_matched_by_source` (needs Postgres 17; the test container runs 18);
   - `then_delete`, `then_do_nothing`, `then_update_set`, and `then_insert_values`;
   - `returning`.

   SQLite rejects it at compile time (Q4). Tests: `merge.test.ts:39`, `:226`, `:316`, `:513`, `:989`, `:1165`, and a Postgres execution test. Commit: `feat(core): merge into on Postgres`.

9. **Transaction settings on the closure form.** RI-1 by Q9: `TransactionBuilder` with `set_isolation_level`, `set_access_mode`, and `execute(callback)`; the closure keeps its rollback-on-`Err` and commit-on-`Ok` behavior. Every call site moves. Tests: the settings reach the database (Postgres `show transaction_isolation` and a write refused in read-only mode; SQLite ignores the settings, as D47 and Kysely's SQLite dialect do, so its conformance profile keeps `transaction_settings` false); the existing transaction conformance cases pass unchanged in behavior. Roadmap RI-1 is marked landed. Commit: `feat(core): transaction settings on the closure form`.

10. **Docsite sync.** This phase updates:
    - the query builder guide, split into subpages (joins, expressions and functions, set operations and CTEs, inserts and upserts, JSON);
    - the Plugins page, which drops its "Planned" warning and documents the built-ins;
    - the Limitations page and the Roadmap page;
    - the comparison pages that list these features;
    - `llms.txt`, which is checked to cover the new pages;
    - the release notes `## Unreleased`.

    Every changed snippet is run. Validation: `just docsite-build` and `rumdl check .`. Commit: `docs: the full query surface in the guide`.

11. **Agent docs sync and ledger close.** This phase updates:
    - `architecture.md`: the D entry for S1 to S6 and the picks, the K-rows checked, and the line 19 note "plugins not yet" updated;
    - `roadmap-00001` Phase 4, RI-1, and RI-5 set to landed;
    - `shape.md`, `rust.md`, `crates/AGENTS.md`, and the index;
    - the plan, moved to `archive/`;
    - a handover.

    Commit: `docs: record surface parity and close plan-00012`.

12. **Final validation.** Run `just verify`, `just hack`, `just test-sqlite`, `just test-pg` three times, the docsite build, and a live CLI run (`sql` with a CTE and a window function against both databases). Commit: none if green.

## Explicitly out of scope

- The typed layer (roadmap Phase 5) and `kiseri codegen`.
- MySQL and MSSQL forms (`on duplicate key update`, `top`, `output`, `apply` joins).
- `explain`, `modify_front`, `modify_end`, `$if`, and `$call` (Q7).
- A window frame clause (`rows between …`). Kysely has none, so `sql::raw` covers it.
- Dynamic references (`db.dynamic`).
