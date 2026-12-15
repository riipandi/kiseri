# Kysely surface for Phase 4 (surface parity)

updated: 2026-12-15T16:00:00+07:00

These notes were read from Kysely at commit `5c32a230ee780f3392460da41f6b756d665b27f6`, the same commit as `kysely.md`. Paths are relative to `src/` unless they start with `test/`. Line numbers are approximate; re-read the file before porting. Kysely's tests mark a dialect `NOT_SUPPORTED` when its own suite skips that case. That flag is not a compiler guard: Kysely emits lateral joins, `materialized`, `merge`, and `distinct on` for every dialect, without checking.

## Compiler baseline

- The Postgres compiler overrides only `sanitizeIdentifier`. The SQLite compiler overrides the placeholder (`?`), `visitOrAction` (it prepends `or `), `visitDefaultInsertValue` (`null`), `sanitizeJSONPathMemberValue` (escapes `\`), and the explain wrappers.
- Select clause order (`default-query-compiler.ts:156-259`): with, `select`, distinct on, front modifiers, selections, from, joins, where, group by, having, set operations, order by, limit, offset, end modifiers.
- A select gets parens unless its parent is Parens, Insert, CreateTable, CreateView, or SetOperation (`:157-163`). Insert, update, and delete get parens unless the parent is Parens, Raw, or When (`:306-310`).

## Aliased expressions (the base for most items)

- `Expression.as(alias)` returns an `AliasedExpression`, whose node is an `AliasNode { node, alias }`. Aggregate builders, JSON path builders, and subquery builders each have their own `as`.
- `.select()` accepts `'col as alias'`, an aliased expression, `(eb) => aliased`, or an array of these (`parser/select-parser.ts`). `visitAlias` (`:479`) writes `<node> as <alias>`.
- Test `select.test.ts:314`: `select (select "name" from "pet" where "person"."id" = "pet"."owner_id") as "pet_name" from "person" where "first_name" = $1`.
- Test `:946`: `select cast("price" as double precision) as "price" from "toy"`.

## Joins

- `innerJoin`, `leftJoin`, `rightJoin`, and `fullJoin` each take `(table, k1, k2)`, `(table, (join) => join…)`, or `(table)` (`parser/join-parser.ts`). `crossJoin(table)`. The lateral forms are `innerJoinLateral`, `leftJoinLateral`, and `crossJoinLateral`.
- `JoinBuilder` has `on(lhs, op, rhs)` or `on(expr)`, `onRef(lhs, op, rhs)`, and `onTrue()` (raw `true`). Calls are joined with `and`; there is no `orOn`.
- Nodes: `JoinNode { joinType, table, on? }`. Join types are inner, left, right, full, cross, `LateralInnerJoin`, `LateralLeftJoin`, `LateralCrossJoin`, `Using`, and the T-SQL apply forms.
- SQL: `inner join lateral (…) as "p" on true`. Lateral is skipped for SQLite in the tests (`join.test.ts:777`).
- An update join needs a prior `.from()`, and a delete join needs a prior `.using()`; otherwise the compiler throws (`:861`, `:434`).

Tests:

- `join.test.ts:225`: `… on "pet"."owner_id" = "person"."id" and "pet"."name" in ($1, $2, $3) and ("pet"."species" = $4 or "species" = $5 or "species" = (select 'hamster' as "hamster" from "pet" limit $6))`.
- `:112`: `inner join (select "owner_id" as "oid", "name" from "pet") as "p" on "p"."oid" = "person"."id"`.

## CTEs

- `with(name, expr)` and `withRecursive(name, expr)` live on the query creator (`query-creator.ts:656`, `:680`). `expr` is a builder or `(db) => builder`, and it may be a select, insert, update, or delete. `name` is a string, possibly with a column list (`'arnold(id, first_name)'`), or `(cte) => cte('n').materialized()` / `.notMaterialized()`.

- Nodes:
  - `WithNode { expressions, recursive? }`
  - `CommonTableExpressionNode { name, materialized?, expression }`
  - `CommonTableExpressionNameNode { table, columns? }`

  The select, insert, update, delete, and merge nodes each carry a `with` slot.

- SQL: `with [recursive ]"n"("a", "b") as [materialized |not materialized ](…)`. There is no space before `(` in the column list.

- Trap: `recursive` is set only when the `WithNode` is created (`query-creator.ts:689-693`), so `with(…).withRecursive(…)` emits no `recursive`.

- Dialects: the recursive and DML-in-CTE tests run on Postgres only. `materialized` is skipped on SQLite in the tests, though SQLite 3.35 and later parses it. A plain CTE feeding an insert runs on both.

Test `with.test.ts:240`: `with recursive "ancestors"("name", "parent") as (select … union all select … inner join "ancestors" on …) select "name" from "ancestors"`.

## Set operations

- `union`, `unionAll`, `intersect`, `intersectAll`, `except`, and `exceptAll` take an expression, an array, or `(eb) => …`. Each becomes a `SetOperationNode { operator, expression, all }` in `SelectQueryNode.setOperations`.
- `visitSetOperation` (`:1309`) writes `<op> [all ]<expr>` after having and before order by, limit, and offset, so the order by and limit apply to the whole compound. Operands get no parens; `eb.parens` adds them.
- `intersect all` and `except all`, and a parenthesised operand, are Postgres only in the tests.

Test `set-operation.test.ts:321`: `… union … union all … intersect … except … order by "name"`.

## On conflict and the SQLite `or` actions

- `onConflict((oc) => …)`:
  - Target: `column`, `columns`, `constraint(name)`, `expression(expr)`.
  - Index predicate: `where`, `whereRef`.
  - Action: `doNothing()` or `doUpdateSet(obj)`, followed by `where` / `whereRef`. The excluded row is reached by `eb.ref('excluded.name')`.
- Node: `OnConflictNode { columns?, constraint?, indexExpression?, indexWhere?, updates?, updateWhere?, doNothing? }`.
- `visitOnConflict` (`:917`) writes `on conflict` plus one target. Columns, constraint, and expression are checked in that order and the first one set wins. Then come `where …`, `do nothing` or `do update set … [where …]`, and `returning` after that.
- `orIgnore`, `orAbort`, `orFail`, `orReplace`, and `orRollback` produce an `OrActionNode`. SQLite writes `insert or <action> into`. The default compiler writes `insert ignore into` on Postgres, which is invalid there. `replaceInto` sets `replace: true`.
- `on constraint` and the update-side `where` are Postgres only in the tests.

Tests:

- `insert.test.ts:401`: `… on conflict ("name") do nothing`.
- `:631` (Postgres): `… on conflict ("name") where "name" = $4 do update set "species" = $5, "name" = "excluded"."name" where "excluded"."name" != $6 returning *`.

## Case

- The entry points are `eb.case()` and `eb.case(ref)`. The builder states are `when(lhs, op, rhs)`, `when(expr)`, or (after `case(value)`) `when(value)`; `whenRef`; `then` and `thenRef`; `else` and `elseRef`; and `end()` or `endCase()`.
- Nodes: `CaseNode { value?, when[], else?, isStatement? }` and `WhenNode { condition, result? }`.
- `then` and `else` inline numbers, booleans, and null as immediates (`parser/value-parser.ts:57-71`). Strings are bound as parameters.

Tests:

- `case.test.ts:228`: `case when "gender" = $1 then $2 when "gender" = $3 then $4 else null end`.
- `select.test.ts:351`: `count(case when "first_name" = $1 then 1 end)`.

## Functions, aggregates, windows

- `eb.fn(name, args)` builds a `FunctionNode`. `fn.agg(name, args)`, `count`, `sum`, `avg`, `min`, `max`, and `countAll(table?)` return an `AggregateFunctionBuilder`. `coalesce` is a plain function.
- Arguments are references. A string is a column, so a literal needs `eb.val` or `sql.lit`.
- The aggregate builder has `distinct()`, `orderBy` (inside the parens), `withinGroupOrderBy`, `filterWhere` and `filterWhereRef`, `over((ob) => ob.partitionBy(…).orderBy(…))`, and `as`. There is no frame clause.
- Nodes:
  - `FunctionNode { func, arguments }`
  - `AggregateFunctionNode { func, aggregated, distinct?, orderBy?, withinGroup?, filter?, over? }`
  - `OverNode { partitionBy?, orderBy? }`
- SQL: `name([distinct ]args[ order by …])[ within group (order by …)][ filter(where …)][ over(partition by … order by …)]`. Note that there is no space in `filter(where` or in `over(`.
- `filter(where …)` runs on both Postgres and SQLite.

Tests:

- `aggregate-function.test.ts:92`: `count(distinct "id") as "count"`.
- `:330`: `over(partition by "gender" order by "last_name" asc, "first_name" asc)`.
- `:1036`: `rank() over() as "rank", string_agg(distinct "first_name", ',')`.

## JSON

- Helpers (`helpers/postgres.ts`, `helpers/sqlite.ts`) are `sql` templates, not nodes:
  - Postgres:
    - `jsonArrayFrom(e)` is `(select coalesce(json_agg(agg), '[]') from e as agg)`.
    - `jsonObjectFrom(e)` is `(select to_json(obj) from e as obj)`.
  - SQLite rebuilds the key list from the subquery's selections (`util/json-object-args.ts`; `selectAll` throws):
    - `jsonArrayFrom` is `(select coalesce(json_group_array(json_object('k', "agg"."k", …)), '[]') from e as agg)`.
    - `jsonObjectFrom` uses `json_object` the same way.
  - `jsonBuildObject` is `json_build_object` on Postgres and `json_object` on SQLite.
- Paths:
  - `eb.ref(col, '->' | '->>' | '->$' | '->>$')` returns a builder with `.key(k)` and `.at(i | 'last' | '#-N')`.
  - `->` and `->>` give an operator chain, for example `"profile"->'auth'->>'roles'`; this form works on Postgres and SQLite.
  - `->$` and `->>$` give a path string, for example `"profile"->>'$."auth"."roles"'`; this form is SQLite and MySQL only.
  - The SQLite compiler escapes `\` in member names.
- SQLite returns JSON as text, so it needs `ParseJSONResultsPlugin`.

## Plugins

- Interface: `transformQuery({ queryId, node }) -> node` (the node kind must not change) and an async `transformResult({ queryId, result }) -> result`.
- Registration: `new Kysely({ plugins })`, `withPlugin` (appends), `withoutPlugins`, and `withSchema(s)`, which puts a `WithSchemaPlugin` at the front.
- Both hooks run in registration order. `transformResult` is not reversed.
- The transform runs in `toOperationNode()`. A sub-builder made from a plugin-bearing `db` is transformed once on its own and again as part of the outer tree (`camel-case.test.ts:318` guards that case). Builders made from `eb` use a no-op executor.

The five plugins:

- **`WithSchemaPlugin(schema)`.** It qualifies every table in from, join, into, table, and using, plus references. It skips CTE names. It is skipped on SQLite.
- **`HandleEmptyInListsPlugin({ strategy })`.** It has no default strategy. `replaceWithNoncontingentExpression` writes `1 = 0` and `1 = 1`. `pushValueIntoList` writes `in (null)` and `cast(lhs as char) not in ('…')`. kiseri's compiler already writes `1 = 0` and `1 = 1` (K7).
- **`ParseJSONResultsPlugin`.** It works on results only. It parses strings that look like `{…}` or `[…]`. The options are `shouldParse`, `objectStrategy`, and `reviver`. It skips `__proto__`.
- **`DeduplicateJoinsPlugin`.** It drops structurally equal joins on select, update, and delete.
- **`CamelCasePlugin(opts)`.** It snake-cases every `IdentifierNode` and camel-cases the keys of result rows. Raw SQL, function names, and JSON members are left alone. The options are `upperCase`, `underscoreBeforeDigits`, `underscoreBetweenUppercaseLetters`, and `maintainNestedObjectKeys`. Register it after `ParseJSONResultsPlugin`.

## Merge

- `mergeInto(table)` is followed by `.using(source, k1, k2 | joinCb)`. Then come `whenMatched()`, `whenMatchedAnd(…)` and `whenMatchedAndRef(…)`, `whenNotMatched` with its `And` forms, and `whenNotMatchedBySource` with its `And` forms. The actions are `thenDelete()`, `thenDoNothing()`, `thenUpdate(cb)` / `thenUpdateSet(obj)`, and `thenInsertValues(obj)`. `returning` follows.
- Nodes: `MergeQueryNode { into, using: JoinNode, whens[], with?, returning? }`, `WhenNode`, and `MatchedNode { not, bySource }`. Each action is raw text (`delete` or `do nothing`), an update node with no table, or an insert node with no `into`.
- SQL: `merge into "person" using "pet" on … when matched [and …] then delete | update set … when not matched then insert (…) values (…) [returning …]`.
- Kysely tests merge on Postgres and MSSQL only. SQLite has no `merge` statement. `by source` and `returning` with `merge_action()` need Postgres 17.

## Other core surface

| Item | Where | Size |
| --- | --- | --- |
| `distinctOn` | `select-query-builder.ts:416`; Postgres only | small |
| `forUpdate`, `forShare`, `forKeyShare`, `forNoKeyUpdate`, `skipLocked`, `noWait` | `:2294-2360`; Postgres, not SQLite | small |
| Insert from a select | `.columns([…]).expression(select)`, `insert.test.ts:188` | small |
| `updateTable … from`, `deleteFrom … using` | `update-query-builder.ts:236`, `delete-query-builder.ts:277` | small |
| `eb.between`, `eb.cast` | `expression-builder.ts:1284`, `:1353`; `cast("price" as double precision)` | small |
| `eb.parens`, `eb.neg`, `eb.tuple`, `eb.refTuple` | `expression-builder.ts:1224-1350` | small each |
| `selectNoFrom` | `query-creator.ts:224` | small |
| `explain`, `modifyFront`, `modifyEnd`, `$if`, `$call`, `top`, `fetch` | various | small; `top` is MSSQL only |
| `ImmediateValuePlugin`, `SafeNullComparisonPlugin` | `plugin/` | small |
