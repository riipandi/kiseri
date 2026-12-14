---
status: considering
created: 2026-12-12T18:17:14+07:00
updated: 2026-12-14T22:12:54+07:00
summary: "The final security pass over crates/kiseri/src found one public path that puts a dynamic String into SQL without AssertSqlSafe (Op::Custom with a public RawNode), now sealed, and two compiler edges reachable only through hand-built nodes: the text immediate is resolved (plan-00003 phase 1), the unary minus is resolved (plan-00007 phase 1)."
count: 3
---

# Raw SQL reachable without `AssertSqlSafe`, and two node-level compiler edges

Found by the phase 8 security pass of plan-00001 (identifier quoting, literal escaping, raw sealing, parameter numbering, `in ()` and `= None` rewrites). Quoting, escaping, numbering, and the rewrites were checked by probe and are sound: `"` is doubled in both dialects, a hostile name stays one identifier, `$n` and `?` follow the order values are pushed, and the rewrites drop no parameter that is still referenced. Each item below was reproduced with a scratch test (removed again).

## `Op::Custom(RawNode)` takes a `String` into SQL text

- status: resolved (plan-00002 phase 1, `3bbb94f`; D38)
  area: kiseri/operation_node, kiseri/parser
  summary: `Op::Custom` holds a `RawNode` whose `sql_fragments: Vec<String>` is public (`crates/kiseri/src/operation_node/raw_node.rs:14`, `crates/kiseri/src/operation_node/operator_node.rs:40`), and `where_`, `where_ref`, and `ExpressionBuilder::cmp` accept any `Op` through `TryInto<Op>`. So `where_("a", Op::Custom(RawNode { sql_fragments: vec![user_string], parameters: vec![] }), 1)` compiles to `select * from "wizard" where "a" = 1; drop table wizard; -- $1` (reproduced on Postgres). `sql::raw(String)` is rejected at compile time (`crates/kiseri/src/raw_builder/sql.rs:66`), so this path breaks the promise of the seal. Fixed by plan-00002 phase 1: option 1 below.
  plan: plan-00002 phase 1 (owner chose sealing `RawNode`, 2026-12-12)
  evidence: `RawNode`'s fields are private (`crates/kiseri/src/operation_node/raw_node.rs:21`); `RawNode::new` and `Op::custom` take `impl IntoRawSql` (`raw_node.rs:31`, `crates/kiseri/src/operation_node/operator_node.rs:64`); the probe is now a `compile_fail` doc test (`raw_node.rs:12`) and `Op::custom(String)` has another (`operator_node.rs:56`); `just verify` green; snapshot for `Op::custom` on both dialects at `crates/kiseri/tests/where.rs:180`.
  note (options considered): (1) keep `RawNode` public for plugins but make its fields private, with `RawNode::new(impl IntoRawSql, parameters)` and `Op::custom(impl IntoRawSql)` as the only constructors, so a dynamic string needs `AssertSqlSafe` (recommended); (2) make the `Op::Custom` payload a new sealed `CustomOp` type, leaving `RawNode` as it is; (3) leave as is and document `RawNode` and `Op::Custom` as the unchecked path, as Kysely's `RawNode.createWithSql` is.
  note: the same shape exists in Kysely (`OperatorNode` takes any `Expression`, `RawNode.createWithSql` takes any string); D15 chose to be stricter, so the gap contradicts D15 rather than Kysely.

## Unary minus before a negative immediate writes a SQL comment

- status: resolved (plan-00007 phase 1; K70)
  area: kiseri/query_compiler
  summary: `unary_operation` writes no space after `-` (`crates/kiseri/src/query_compiler/default_query_compiler.rs:963`), so `-` over an immediate `-1` compiles to `--1`, a line comment that swallows the rest of the statement (reproduced through `PostgresQueryCompiler` on a hand-built tree: `select --1 from wizard where secret = 1`). No builder makes a unary minus today and `sql::lit(-1)` is only reachable as an operand of a binary operator, which is spaced, so it is unreachable from the public builders. Kysely's compiler has the same code.
  plan: plan-00007 phase 1 fixed it ahead of the trigger: `unary_operation` writes a space when the operand's text starts with `-` (`crates/kiseri/src/query_compiler/default_query_compiler.rs:963`).
  evidence: `unary_minus_over_a_negative_immediate_is_spaced` (`crates/kiseri/tests/query_compiler.rs:556`) asserts text and parameters through `PostgresQueryCompiler` and `SqliteQueryCompiler`: `- -1`, `-$1` and `-?`, `- -"id"`; `just verify` green.
  trigger: none.

## A text immediate escapes `'` only

- status: resolved (plan-00003 phase 1, `3567f16`; D52)
  area: kiseri/query_compiler
  summary: `append_immediate_value` writes text as `'...'` with `'` doubled (`crates/kiseri/src/query_compiler/default_query_compiler.rs:83`). On Postgres with `standard_conforming_strings = off` a backslash also escapes. Unreachable from the builders: `sql::lit` and `eb.lit` reject text (`crates/kiseri/src/parser/value_parser.rs:37`) and `parse_value_binary_operation` marks only `Null` and `Bool` immediate. A plugin that edits the public `ValueNode.immediate` field could reach it.
  plan: plan-00003 phase 1 fired the trigger: a column default and a partial-index condition write text into the SQL. Text now goes through the `append_string_literal` hook (`crates/kiseri/src/query_compiler/default_query_compiler.rs:67`), which Postgres overrides to write `E'...'` with `\` and `'` doubled (`crates/kiseri-postgres/src/dialect/postgres_query_compiler.rs:22`); SQLite keeps `'` doubling. A text with `'` and `\` round-trips through a live `create table ... default` on both databases (`crates/kiseri-sqlite/tests/schema.rs`, `crates/kiseri-postgres/tests/schema.rs`).
  trigger: none.
