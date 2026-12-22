# SQL Server (T-SQL) against Kiseri and Kysely's MSSQL dialect

Updated 2026-12-22. Feeds roadmap DR-6 (target v0.7.0). Kysely pinned at `5c32a230ee780f3392460da41f6b756d665b27f6`
. Kiseri at v0.6.0 on `main`. Probes ran against SQL Server 2022 CU28
(16.0.4335.5, Developer, Docker `--platform linux/amd64`), with the version-sensitive ones repeated on 2019
(15.0.4520.7) and 2025 (17.0.5075.4). The probe scripts and logs were scratch files and were not kept; their results are quoted here.
The Rust driver crate is another researcher's scope and is only touched where the dialect depends on it.

## Answer in one paragraph

SQL Server is the hardest dialect so far for Kiseri's closed `Printer`. Quoting, `@N` placeholders, `+`/`concat`,
`cross apply`, CTEs (without `recursive`), window functions, set operations, `default values`, FK actions, filtered
indexes, `drop ... if exists`, identity columns, savepoints, transactional DDL and `sp_getapplock` all map cleanly.
Six statement shapes the printer hard-codes do not run on T-SQL and need new core hooks, not a dialect override of an
existing one: `limit`/`offset` (T-SQL has `offset .. rows fetch next .. rows only`, which requires `order by`, or
`top`), `returning` (T-SQL writes `output inserted.x` in the middle of the statement, with a mandatory
`inserted.`/`deleted.` prefix), `with recursive` (the keyword is a syntax error), `delete ... using` (`from` instead),
the savepoint SQL (`save transaction` / `rollback transaction`, no release), and the migrator's own `create table if
not exists` plus a `timestamp` column (T-SQL has no `if not exists` on `create table`, and `timestamp` is a
`rowversion` that rejects inserts). A dozen smaller things need dialect hooks that already exist (`[ ]` quoting with
asymmetric escaping, `1`/`0` booleans, `N'..'` literals, cast type names, `identity`, `current_schema_query`). Kysely
solves the big six by not translating: it has no `limit`, no `returning`, no `on conflict`, and exposes `top()`,
`fetch()`, `output()` builders instead; Kiseri's cross-dialect API (`limit`, `returning`) means the plan must choose
translation over new builders. Real traps found by probing: `T-SQL` statement separators are optional, so a driver
cannot reject a second statement by looking for `;`; a rolled-back savepoint is consumed; `OUTPUT` without `INTO`
fails on a table with an enabled trigger (error 334); default READ COMMITTED makes readers wait behind writers
(needs `READ_COMMITTED_SNAPSHOT` for the conformance suite); `drop column` fails on a column with a default
constraint; unique indexes allow only one NULL. Recommended scope: SQL Server 2022 and 2025 (2019 mainstream support
ended 2025-03-01), two plan phases (core hooks, then driver and conformance), and `on conflict` refused.

## 1. Kysely's MSSQL dialect, file by file (pinned commit, `src/dialect/mssql/`)

| File | Lines | What it does |
| --- | --- | --- |
| `mssql-dialect.ts` | 74 | Wires driver, `MssqlQueryCompiler`, `MssqlAdapter`, `MssqlIntrospector`. |
| `mssql-dialect-config.ts` | 211 | Config: `tarn` pool options, `tedious` factory, `resetConnectionOnRelease`. |
| `mssql-query-compiler.ts` | 127 | See below. |
| `mssql-adapter.ts` | 54 | Flags and migration lock. |
| `mssql-introspector.ts` | 318 | `sys.*` queries. |
| `mssql-driver.ts` | 540 | tarn pool, tedious requests, transactions. |

Compiler (`mssql-query-compiler.ts`):

- `:12` `getCurrentParameterPlaceholder` returns `@${n}`. Quoting is not overridden: the default `"` wrapper
  (`default-query-compiler.ts:1841`) is used, so Kysely depends on `QUOTED_IDENTIFIER ON` (tedious default; with it
  OFF a `"x"` is a string literal, probed).
- `:16` `visitOffset` calls the default (`offset N`) then appends `rows`, which is the first half of
  `offset N rows fetch next M rows only`. `fetch` is a separate node (`FetchNode`, default compiler `:1804`).
- `:26-89` `compileColumnAlterations`: T-SQL has one `add` and one `drop` per statement, so adds are grouped under a
  single `add`, drops under a single `drop`. `:91` `visitAddColumn` omits the `column` keyword (`alter table t add
  c int`, `add column` is a syntax error 156). `:95` `visitDropColumn` writes `drop column [if exists]`. `:124`
  `announcesNewColumnDataType` is false: `alter column c nvarchar(50)` has no `type` keyword.
- `:105-108` `visitMergeQuery` appends `;`: T-SQL requires a terminator after `merge` (error 10713, probed).
- `:110` `visitCollate` validates the name against `[a-z0-9_]`.
- Default compiler nodes MSSQL relies on: `OutputNode` `:1810` (`output inserted.x` / `deleted.x`, `outputAll`),
  `TopNode` `:1815` (`top (n) [percent] [with ties]`, written as a literal, not a parameter), `FetchNode` `:1804`,
  `cross apply` / `outer apply` join types (`JOIN_TYPE_SQL` near `:1960-1975`).

Adapter (`mssql-adapter.ts`):

- `:10` `supportsCreateIfNotExists = false`, `:14` `supportsTransactionalDdl = true`, `:18` `supportsOutput = true`.
- Lock, `:22-54`: `exec sp_getapplock @DbPrincipal = 'dbo', @Resource = <DEFAULT_MIGRATION_TABLE>, @LockMode =
  'Exclusive', @LockOwner = 'Session'` with no `@LockTimeout` (the default is the session's `LOCK_TIMEOUT`, which is
  infinite) and the return value discarded; release is `sp_releaseapplock` with the same arguments. The resource is the
  constant default table name even when the user names another table (a Kysely quirk, not worth copying).
- `migrator.ts:827-834` checks `supportsCreateIfNotExists` and guards with an existence check instead.

Introspector (`mssql-introspector.ts`):

- Tables and views come from `sys.tables` union `sys.views` joined to `sys.columns`, `sys.types`, `sys.schemas`, and
  `sys.extended_properties` (`MS_Description`, `:54`, `:111`).
- `:145` `isView = table_type === 'V '`; `:155-157` `hasDefaultValue = default_object_id > 0 || generated_always_type
  != 'NOT_APPLICABLE' || is_identity || is_computed || is_rowguidcol` (identity counts as a default; Kiseri's
  conformance expects the opposite, see section 6); `:160` `isAutoIncrementing = is_identity`; `:162` `isNullable =
  column nullable && type nullable`.

Driver (`mssql-driver.ts`):

- tarn pool, one tedious `Connection` per pooled resource; `:343` validation is `select 1`.
- `:287-308` isolation levels via tedious `ISOLATION_LEVEL`: read uncommitted, read committed, repeatable read,
  serializable, snapshot. No access mode.
- `:246` `savepoint` is `connection.saveTransaction(name)`; `:96-100` `rollbackToSavepoint` is
  `rollbackTransaction(name)`; no `releaseSavepoint` (the controlled-transaction test marks it not supported).
- `:224-227` `numAffectedRows` is the request's `rowCount`; parameters are named `String(i + 1)` and typed by JS value
  (NVarChar, Int, BigInt, Float, Bit, DateTime, VarBinary, `:455-532`).

Kysely's test setup is a guide for what a Kiseri harness needs: `sa`, `ALTER DATABASE .. SET
ALLOW_SNAPSHOT_ISOLATION ON`, `DELAYED_DURABILITY = FORCED`, ids created `identity().notNull().primaryKey()`, ids read
back with `output('inserted.id')`, `top(n)` for limit, `.orderBy(..).offset(0)` to let a subquery keep its `order by`,
json columns as `nvarchar(max)`, booleans as `bit`. The researcher's scratch list (not kept) had every test Kysely marks
`NOT_SUPPORTED` for MSSQL; the groups are: `filter (where)`, `nulls first/last`, `limit/offset`, `explain`, `lateral`
(use apply), `returning` (use output), self-referencing CTE keyword, insert-or-ignore/on conflict/on duplicate
key/replace, all JSON traversal, `for update`/`distinct on`, `intersect all`/`except all`, `delete using`, `create table
if not exists/as/temporary/deferrable/partition/generated identity`, `create index if not exists/using/expression`,
materialized and temp views, `rename table/column/constraint`, `set/drop not null/default`, enums and types.
`mssql_expectations.txt` has the 46 SQL strings Kysely asserts for MSSQL (for example `alter table "test" add
"date_col" date not null`, `drop index "x" on "test"`).

## 2. Every form Kiseri's `DefaultQueryCompiler` writes, against T-SQL

Legend: **runs** = the default text is valid T-SQL; **hook** = an existing hook suffices; **new** = needs a new hook or
node in the core printer; **refuse** = no T-SQL equivalent, use `check_clause`. All probed on 2022 unless noted.
Compiler line numbers are `crates/kiseri/src/query_compiler/default_query_compiler.rs`.

### 2.1 Tokens

| Form | Result | Evidence and fix |
| --- | --- | --- |
| Identifier `"x"` | runs if `QUOTED_IDENTIFIER ON` | OFF turns it into a string literal; `-I` in sqlcmd. Driver must guarantee ON (tedious default) or the dialect uses `[x]` which always works. |
| Identifier `[x]` | hook | `get_left/right_identifier_wrapper` give `[`/`]`; **`sanitize_identifier` (`:298`) doubles both wrapper chars and must be overridden to double only `]`** (`[a[b]` is valid, `]` is `]]`). |
| Placeholder | hook | `get_current_parameter_placeholder(n)` (`:290`) returns `@1`..; names are free under `sp_executesql`. tiberius names `@P1`; the driver adapts (unverified). Limit: 2100 parameters per request (documented; my probe script failed on a syntax slip, unverified). |
| `true`/`false` immediates | hook | `true` is "Invalid column name"; `where 1` and `select (1=1)` invalid. `append_immediate_value` (`:355`) must write `1`/`0`; a bare boolean predicate is not an expression, so `where flag` must become `flag = 1` (core question: does the printer ever emit a bare boolean column? unverified). |
| String literal `'x'` | hook | `append_string_literal` should write `N'..'`; a plain `'héllo ☃'` is lossy (`?`). Values are bound as `nvarchar` normally; immediates and defaults are what it protects. |
| `\` in strings | runs | T-SQL does not treat `\` as an escape; only `'` is doubled (probed: `N'a\b''c'` is 5 characters; the case name is `a_text_default_with_a_quote_and_a_backslash_round_trips`, not found in `cases.rs` by grep, so unverified). |
| `\|\|` concat | refuse or rewrite | `\|\|` is error 102. `+` concatenates and yields NULL on NULL; `concat()` is null-safe. Kiseri's `concat` helper (if it writes `\|\|`) needs a hook; unverified which helper emits it. |
| `in ()` | runs | Kiseri rewrites to `1 = 0` (`binary_operation`); T-SQL rejects an empty list. |

### 2.2 Select

| Form | Result | Evidence and fix |
| --- | --- | --- |
| `limit n` | **new** | Error 102. See the options in section 7, decision 2. |
| `offset m` | **new** | `offset m rows` is valid only after `order by`; `fetch` only after `offset`. `Clause::OffsetWithoutLimit` (`:243`) is the wrong refusal: T-SQL accepts offset alone (`order by x offset 5 rows`). |
| `limit` without `order by` | **new** | `order by (select null) offset 0 rows fetch next n rows only` works and leaves order undefined; `order by 1` (Quaint) changes meaning. `top (n)` needs no `order by` but is wrong in a set-operation branch (`top` limits only its own branch, probed). |
| `limit 0` | new/server error | `fetch next 0 rows` is error 10744; negative offset is 10742. `top (0)` is valid. |
| `order by` in subquery, CTE, derived table | error 1033 | `order by` is only valid there with `top` or `offset`. Kiseri's subqueries keep their `order by`; the compiler would have to drop it or add `offset 0 rows` (SQLAlchemy drops it; Kysely tests use `.offset(0)`). |
| `nulls first/last` | refuse | `nulls last` invalid; NULLs sort first ascending. `check_clause` has no `NullsOrdering` variant today (see 8). |
| `distinct on` | refuse | Error 156 (`Clause::DistinctOn` exists). |
| `for update`, `for share`, `skip locked`, `nowait` | **new** or refuse | `for update` is error 1003. Table hints exist: `from "t" with (updlock, rowlock)`, `readpast` (skip locked), `holdlock`; they go after the table, not at the statement end, so the printer needs a new position. Recommend refuse `Clause::RowLock`/`KeyRowLock`/`ForShare` first. |
| `cross join`, `inner`, `left`, `right`, `full join` | runs | Probed. |
| `lateral` | refuse | Error 156/102; `cross apply` / `outer apply` are the T-SQL forms (Kysely emits them as join types). Kiseri's `LateralJoin` refuse stays; an apply join type is a feature, not a requirement. |
| `with` / CTE | runs | `with c as (..) select/insert/update/delete` all run. **`recursive` keyword is error 102**; T-SQL recurses without it. **New**: hook to drop the word (`:1629`). `materialized`/`not materialized` is error 102: refuse `Clause::MaterializedCte`. |
| Recursive CTE without keyword | runs | Probed with the seed. |
| `union`, `union all`, `intersect`, `except` | runs | `union (select ..)` ok; `order by` and `offset/fetch` at the top level of a union are valid. `intersect all`/`except all` is error 324: refuse (`Clause::IntersectAll/ExceptAll`). |
| Window functions | runs | `over (partition by .. order by ..)`, `row_number`, `rank`, `sum() over` all ran. |
| `filter (where ..)` | refuse | Error 156 (`Clause::FilterWhere`); `sum(case when .. then x end)` is the rewrite. |
| `between symmetric` | refuse | Error 102 (`Clause::BetweenSymmetric`). |
| `is [not] distinct from` | version | Works on 2022 and 2025, error on 2019. |
| `cast(x as t)` | hook | `get_cast_data_type` (`:399`): `text` is error 529 -> `nvarchar(max)`; `timestamp` is rowversion (never what a user means); `varchar`/`nvarchar` with no length truncates at 30; `boolean` is not a type -> `bit`; `uuid` -> `uniqueidentifier`; `double precision`, `bigint`, `integer`, `smallint`, `real`, `float` run. |
| Aggregates | runs | `count(*)` is `int` not `bigint` (wrap `count_big` or cast); `sum(int)`, `avg(int)` stay `int` (avg of 5,9 is 7); `/` between ints truncates (`7/2 = 3`); `string_agg(x, ',') within group (order by x)` runs (2017+). |
| JSON path, `->`, `->>` | refuse | No operators. `json_value(col, '$."wand"."wood"')` and `json_query(..)` work (quoted members ok, `strict` paths error 13608); the 2022 `json` type does not exist (2025 has it, probed). `Clause::JsonPath`/`JsonOperatorChain` refuse. |
| Literal/typed value helpers (`json_object`, `greatest`, `least`, `datetrunc`) | version | 2022+ only. |

### 2.3 Insert, update, delete

| Form | Result | Evidence and fix |
| --- | --- | --- |
| `insert .. values (..), (..)` | runs | Limit 1000 row value expressions per statement (error 10738, probed: 1000 rows ok, 1001 fails); a batch insert of more must chunk. |
| `insert .. default values` | runs | Probed, also with `output`. |
| `insert ... select` | runs | Probed. |
| `returning` | **new** | Error 102. T-SQL: `insert into t (a) output inserted.id, inserted.name values (..)`; `update t set .. output inserted.x, deleted.x where ..`; `delete from t output deleted.x where ..`; `output inserted.*` works. The clause sits before `values`/`select`/`where`/`from`, and every column needs a prefix. See decision 3. |
| `output` on a table with an enabled trigger | server error | Error 334; workaround `output .. into @table` then `select`. Document; do not emulate. |
| `on conflict` / `insert ignore` / `on duplicate key update` / `replace into` | refuse | `on conflict` error 156. `MERGE` is the only SQL equivalent (needs `;`, `holdlock` for safety, `then do nothing` does not exist, duplicate source rows raise 2627). `IGNORE_DUP_KEY = ON` on an index silently skips duplicates (prints "Duplicate key was ignored."). Kiseri has no merge builder; `Clause::MergeInto` is refused in every dialect. Recommend refuse. |
| `update .. set .. from u where ..` | runs | The Postgres shape, target not repeated in `from`, works; so do `from t join u on ..` forms and aliases. `update_from` Profile flag true. |
| `delete from t using u` | **new** | Error 102. `delete from t from t inner join u on ..` and `delete w from w join ..` work; a hook can write `from` for `using`. |
| Multi-table `update`/`delete` (MySQL syntax) | refuse | `Clause::MultiTableUpdate/MultiTableDelete`. |
| `update .. order by .. limit` | refuse or `top` | `update top (n)` exists but takes no `order by`; refuse `Clause::UpdateOrderByLimit/DeleteOrderByLimit`. |
| CTE before insert/update/delete | runs | `with c as (..) insert/update/delete` ran. |

### 2.4 DDL

| Form | Result | Evidence and fix |
| --- | --- | --- |
| `create table if not exists` | **new** | Syntax error. There is no one-statement form; Kysely refuses it and its migrator guards with an existence check. Options: refuse `Clause` plus migrator uses `if object_id(N'..', N'U') is null create table ..` (a raw-text hook). |
| `create table .. as select` | refuse or rewrite | Error 156; T-SQL is `select .. into new_table from ..`. |
| `create temporary table` | refuse | Error 343; temp tables are `#t`/`##t` names. Tying a `temporary` flag to a `#` prefix is possible but the name changes. |
| `drop table if exists` | runs | 2016+. `drop table .. cascade` is error 156: refuse. Dropping a table referenced by an FK is error 3726. |
| Column types | hook and allow-list | Allow-list (`operation_node/data_type_node.rs`, same as Kysely's) lacks `nvarchar(n)`, `nvarchar(max)`, `varchar(max)`, `bit`, `uniqueidentifier`; has `varchar(n)`, `datetime2`, `varbinary(n)`, `bigint`, `integer`, `double precision`. It also has names that are wrong on T-SQL: `text` (deprecated, no operators), `timestamp` (rowversion), `boolean`, `uuid`, `json`, `serial` (all invalid types). See decision 7. |
| `primary key`, `unique`, `not null`, `check`, `default` inline | runs | Any modifier order (`default 1 not null unique check (..)`) ran. |
| `auto_increment` | hook | `get_auto_increment` (`:346`) returns `identity`; the printer writes it after `primary key` and T-SQL accepts both orders (`"id" int primary key identity`). `identity(10,5)` also valid. `generated .. as identity` is error 156 (`Clause::Identity` refuse); `Clause::AutoIncrement` allowed. |
| `generated always as (expr) [stored]` | refuse or rewrite | T-SQL computed column is `col as (expr) [persisted]` with no type. Refuse `Clause::StoredGeneratedColumn`. |
| `unsigned` | refuse | Error 102 (`Clause::Unsigned`). |
| `references .. on delete cascade/set null/set default/no action` | runs | `restrict` is error 156 (refuse or map to `no action`, which in T-SQL is the same behaviour); `deferrable` error 102 (refuse `Clause::Deferrable`). A cycle or multiple cascade paths is error 1785 (server). |
| `create index`, `unique index` | runs | Unique index allows exactly one NULL (error 2601 on the second) unlike Postgres/MySQL. |
| `create index if not exists` | refuse | Syntax error (`Clause::CreateIndexIfNotExists`). |
| `drop index if exists "i" on "t"` | runs | T-SQL requires `on table` (error 159 without). Profile `drop_index_on_table: true`; the printer must write `on` (the MySQL dialect already has this form). |
| Partial index `where` | runs (limited) | Filtered index accepts simple comparisons and `and`; `or` is error 156. `partial_indexes: true`. |
| Functional/expression index | refuse | Error 102 (`functional_indexes: false`); a computed column plus index is the T-SQL way. |
| `using btree` | refuse | Error 102/35336. |
| `nulls not distinct` | refuse | Error 156. |
| `alter table add column` | **new** | `alter table t add "c" int` (no `column`); several adds under one `add`. |
| `alter table drop column` | **new** | `alter table t drop column "c"`; fails 5074/4922 if the column has a default constraint (even with `if exists`), so a `default` creates a trap; `drop constraint if exists` runs. |
| `alter column .. set data type` | **new** | `alter column "c" nvarchar(50) not null` (no `type`; nullability must be restated or it resets). |
| `set/drop not null`, `set/drop default` | refuse | All syntax errors; default needs a named constraint. |
| `rename column` / `rename to` | **new** | Syntax errors. `exec sp_rename N't.old', N'new', N'COLUMN'` works and prints a "Caution" message; the name is a string argument, so it needs its own escaping path. Refuse unless the plan wants the stored-procedure rewrite. |
| `add constraint unique/check/foreign key/primary key` | runs | Probed; `default .. for col` is a separate form. |
| `drop constraint` | runs | `if exists` also. |
| `create schema` / `drop schema` | runs | `drop schema if exists` runs; `create schema if not exists`, `cascade` do not. A `create schema` must be the only statement in its batch (also `create view`). |
| `create view` | runs but batch-only | Must be the first statement in its batch; with `sp_executesql` per statement this is satisfied. `create or replace view` is error 156; `create or alter view` (2016 SP1) works. Materialized/temp views refuse. |
| `explain` | refuse | No `explain`; `set showplan_xml on` is a session mode (the next statements are not executed and the plan comes back), so it cannot be a prefix; `Clause::ExplainFormat` and the explain wrapper refuse. |
| `drop table` of a table with a `references` | server | Error 3726. |
| `savepoint`, `release`, `rollback to` | **new** | See section 3. |
| `set transaction isolation level` | runs | Plus `read only` refused (error 156). |

## 3. Transactions and errors (probed)

| Fact | Evidence |
| --- | --- |
| DDL is transactional | `begin tran; create table x (a int); rollback;` leaves no table; `@@trancount` 1 -> 0. `transactional_ddl: true`. (`create view`, `create schema`, `alter database` have batch rules, not transaction rules.) |
| A failed statement does not abort the transaction (XACT_ABORT OFF, the default) | Errors 2627, 2601, 515, 547, 208 (missing table), 8134 (divide by zero) leave `@@trancount` 1 and `xact_state()` 1; the transaction can commit. Profile `aborts_after_error: false`. |
| Batch-aborting errors roll the transaction back | Conversion error 245 inside a batch ended with `@@trancount` 0 even with XACT_ABORT OFF; compile errors cancel the whole batch (including the `begin tran` if in the same batch, which produced false results until I split batches). |
| `SET XACT_ABORT ON` | A duplicate key then rolls the transaction back; in `try/catch` the state is 3998 "Uncommittable transaction". Not recommended as a driver default. |
| Savepoints | `save transaction "name"` and `rollback transaction "name"`; quoted names with hostile text work; **no release** (`release savepoint`, `release transaction` are error 102); **rollback to a savepoint consumes it** (a second rollback to the same name is error 6401); saving the same name twice stacks, each rollback consumes one; name max 32 characters (error 103 beyond); outside a transaction error 628; nested `begin tran` only counts (2, commit -> 1, rollback -> 0, and a plain `rollback` ends everything). Kiseri's `savepoint_command` (`crates/kiseri/src/transaction.rs:389`) writes `savepoint `/`rollback to `/`release` + identifier. |
| `begin transaction` inside `sp_executesql` | Leaves the transaction open but raises error 266 (mismatched count); the driver must send begin/commit/rollback as plain batches or TDS transaction-manager requests. |
| Isolation | `set transaction isolation level <level>` persists on the session after commit (the previous level is not restored); the driver must reset it on release (Kysely's `resetConnectionOnRelease`, and tedious `reset` on pool release). `snapshot` needs `ALTER DATABASE .. SET ALLOW_SNAPSHOT_ISOLATION ON` (else error 3952 and the transaction does not start). No `read only` mode. |
| Default READ COMMITTED blocks readers behind an uncommitted writer | Measured 3541 ms wait; `READ_COMMITTED_SNAPSHOT ON` gives 0 ms. The conformance case `the_outer_db_inside_a_transaction_follows_the_connection_model` expects the outer reader not to hang on a pooled connection, so the test database needs RCSI. |
| Row counts | `@@rowcount` correct. A trigger without `SET NOCOUNT ON` emits an extra "n rows affected" done-count; a driver summing done-counts overcounts. `scope_identity()` after a multi-row insert returns the **last** id (SQLite parity; MySQL returns the first). |
| Deadlock victim | Error 1205, transaction rolled back. |
| Concurrency / locks | `sp_getapplock` is session-scoped here (see 4). Lock timeout error is 1222 (not exercised). |

Error numbers and messages (for `DatabaseError::code` and `kind()` mapping; all with severity 14 or 16):

| Condition | Number | Message start |
| --- | --- | --- |
| Primary key / unique constraint | 2627 | `Violation of PRIMARY KEY constraint 'PK_..'. Cannot insert duplicate key in object 'dbo.t'. The duplicate key value is (v).` (same text with `UNIQUE KEY`) |
| Unique index | 2601 | `Cannot insert duplicate key row in object .. with unique index ..` |
| Foreign key | 547 | `The INSERT statement conflicted with the FOREIGN KEY constraint "fk"..` (delete: `The DELETE statement conflicted with the REFERENCE constraint`) |
| Check | 547 | `The INSERT statement conflicted with the CHECK constraint "chk"..` (same number as FK; distinguish by the message word) |
| Not null | 515 | `Cannot insert the value NULL into column 'name', table 'db.dbo.t'; column does not allow nulls. INSERT fails.` (state 2) |
| Missing table | 208 | `Invalid object name 'x'.` |
| Syntax | 102, 156 | `Incorrect syntax near 'x'.` / `near the keyword 'x'.` |
| Truncation | 2628 (2019 and later; 8152 before) | `String or binary data would be truncated in table .., column '..'. Truncated value: ..` |
| Conversion | 245 | |
| Identity insert | 544, 545 | |
| Create exists, drop missing | 2714, 3701 | |
| Deadlock, lock timeout | 1205, 1222 | |

The unique and PK numbers coincide (2627) for constraints; the `kind()` mapper decides on the message word, as the
MySQL mapper does. `not_null_names_table`: the message carries `table 'db.dbo.t'` (a three-part name), so the table
name is the last dotted part. `unique_names_table`: the message carries `object 'dbo.t'`, so true.

## 4. Migrator and adapter

Adapter flags for a `MssqlAdapter` (`crates/kiseri/src/dialect/dialect_adapter.rs`):

| Method | Value | Why |
| --- | --- | --- |
| `supports_returning` | true | `output` exists; the flag is read nowhere in core today (`rg supports_returning`), so the value is documentation. |
| `supports_transactional_ddl` | true | Probed. |
| `supports_savepoints` | true | With the caveats in section 3 (release is a no-op, name length 32). |
| `supports_isolation_levels` | true | `snapshot` needs the database option. |
| `current_schema_query` | override | Default `select current_schema() as schema` is error 102 (`schema` is reserved) and `current_schema()` does not exist. Use `select schema_name() as [schema]` (default schema `dbo`). |
| `acquire_migration_lock` | new | See below. |

Lock design (matches the MySQL adapter's model: poll, 1 hour timeout, `MigrationError::LockTimeout`):

```sql
declare @r int;
exec @r = sp_getapplock @DbPrincipal = N'dbo', @Resource = N'<table>', @LockMode = N'Exclusive',
                        @LockOwner = N'Session', @LockTimeout = 0;
select @r;
```

Return codes probed: 0 granted immediately; 1 granted after waiting (the other session released within the timeout);
-1 timeout (also immediately with timeout 0 when held); -999 parameter or other error. Not exercised: -2 (cancelled),
-3 (deadlock victim). Same session re-acquiring returns 0 and nests (needs two releases). Release: `exec @r =
sp_releaseapplock ..` is 0 when held and -999 plus error 1223 when not held. `@LockOwner = 'Transaction'` without a
transaction is -999, so `Session` is required. The lock is per database (the resource is hashed with the database id),
dies with the session, and survives `begin tran; rollback` (it is session-owned). Polling at 100 ms would use
`waitfor delay '00:00:00.100'` or a Rust sleep; the sleep keeps the lock query a single statement. Treat 0 and 1 as held,
-1 as retry, anything else as an error. The resource name must be at most 255 characters; use the migration table name
(better than Kysely's constant). A session-scoped lock needs the lock and the migrations to run on the same pinned
connection, which `migration/migrator.rs` already does (`pinned`).

Migrator statements that break on T-SQL as written (`crates/kiseri/src/migration/migrator.rs`):

| Where | Line | Problem | Fix |
| --- | --- | --- | --- |
| `ensure_table` | `:310-325` | `create table if not exists` (`:316`) is error 156; `executed_at timestamp` (`:321`) is a `rowversion`, so `insert` fails with error 273 | An adapter flag like Kysely's `supportsCreateIfNotExists`, plus a type for the timestamp column (`datetime2`) from the adapter. With `datetime2` and `current_timestamp` the insert works (local time; `sysutcdatetime()` gives UTC, which matters only if the table is read by hand). |
| `read_applied` | `:328-398`, cast at `:342` | `cast("executed_at" as text)` is error 529 | `get_cast_data_type("text")` -> `nvarchar(max)`; the result is `2026-12-22 07:18:33.6200000` (27 chars), so the `len >= 19` status check holds |
| `record` | `:610-670`, `:631` | `current_timestamp` raw: runs | none |
| `run_sql` | `:695` | Each migration file may contain several statements. T-SQL separates by newline too, but `go` is a client directive, not SQL: a user's `go` lines are not understood by the server | Document: no `go` in migration files |
| `current_schema` | `:714` | See table above | override |

Other facts for the migrator: `delete from "kiseri_migration" where "name" = @1` runs; transactional DDL means a
migration's `create table` rolls back on failure (`transactional_ddl: true`); a `create view`, `create schema`, or
`create procedure` in a migration must be the only statement in its batch, so `run_sql` must send one statement per
batch (it does via the driver) and a user's `create view` followed by another statement in one file fails with error
111, which is a documentation point.

## 5. Introspector

`DatabaseIntrospector::{get_schemas, get_tables}` (`crates/kiseri/src/introspection/mod.rs`). The query takes dialect
placeholders in text and a `Vec<Value>`.

Schemas: `select name as [schema] from sys.schemas where name not in ('sys', 'INFORMATION_SCHEMA', 'guest') and name not like 'db[_]%'`
(the system schemas include `db_owner`, `db_datareader`, and others; probed that `sys.schemas` lists them all).

Tables and views: `sys.objects`/`sys.tables`/`sys.views` joined to `sys.columns`, `sys.types`, `sys.schemas`, and (for
`MS_Description` comments) `sys.extended_properties`. Probed shape and verified fields:

- column name `c.name`, ordinal `c.column_id`, table type `o.type` (`U` or `V `, note the trailing space),
  `schema_name(o.schema_id)`.
- data type `t.name` (no length: `nvarchar`, `int`; a rowversion column reports as `timestamp`, nullability `0`).
- nullable `c.is_nullable`; **identity** `c.is_identity`; **default** `c.default_object_id > 0` (default text from
  `sys.default_constraints.definition` or `information_schema.column_default`, shape `(N'Nimbus 2000')`); computed
  `c.is_computed`.
- Views keep column nullability and `is_identity` of the base column but `default_object_id = 0`, so for views
  `has_default_value` is false while `is_nullable` stays as the table's. Conformance `view_columns_keep_shape` (every
  existing profile either keeps both nullability and default, or neither) matches neither state; it needs a third
  value or the case to assert nullability only.
- `ColumnMetadata.has_default_value` excludes identity in Kiseri's conformance (wizard.id auto-incrementing, no
  default), so the SQL must not copy Kysely's `|| is_identity` rule.
- Names are case-insensitive by collation (`SQL_Latin1_General_CP1_CI_AS` for the server and databases created by
  default); table lookups by name must not be compared case-sensitively in the introspection tests.
- `DatabaseMetadataOptions.migration_table` filter: exclude by name.

## 6. Conformance (`crates/kiseri-conformance`)

### 6.1 Draft `Profile`

| Field | Value | Reason |
| --- | --- | --- |
| `reports_insert_id` | false | The driver has no last-insert-id; `output inserted.id` is the way (decide with the driver). If the driver reads `scope_identity()` it is true, and it returns the last id, so `first_insert_id: false`. |
| `native_value_types` | false for json/uuid/date unless the driver decodes them | No json type (2022); uniqueidentifier and datetimes are native in tiberius. Driver-dependent; unverified. |
| `unique_violation_code` | `Some("2627")` | See section 3 (unique index is 2601, which is a second code; constraints are what the cases use). |
| `primary_key_violation_code` | `Some("2627")` | |
| `missing_table_code` | `Some("208")` | |
| `single_connection` | false | Pool. |
| `transaction_settings` | true | Isolation levels reach the database; access mode does not (the case may need to split access mode). |
| `savepoints` | true | With release as a no-op, name length 32. |
| `isolation_levels` | true | Snapshot needs the database option; the harness sets it. |
| `foreign_key_actions` | true | `restrict` excepted (see 2.4); the case's actions need checking. |
| `aborts_after_error` | false | Statement-level errors leave the transaction usable. |
| `temp_tables` | false | `temporary` refused; `#t` form differs. |
| `ignore_query_finishes` | true? | Requires cancel; unverified with a driver. |
| `migration_lock` | true | |
| `endless_number` | `(select count_big(*) from sys.all_objects a cross join sys.all_objects b cross join sys.all_columns c where abs(checksum(a.object_id, b.object_id, c.column_id)) % 2 = 0)` | Ran >120 s under amd64 emulation (killed). |
| `slow_number` | `(1000000 + (select count_big(*) from sys.all_objects a cross join sys.all_objects b where abs(checksum(a.object_id, b.object_id)) % 2 = 0))` | 3,665,418 rows counted in ~1.5 s here; tune per host. |
| `returning_insert/update/delete` | true if decision 3 picks translation, else false | |
| `on_conflict` | false | Refused. |
| `update_from` | true | Probed. |
| `with_before_insert` | true | Probed. |
| `materialized_ctes` | false | |
| `aggregate_filter` | false | |
| `index_if_exists` | false (create), true for drop | The profile has one flag; check which. |
| `drop_index_on_table` | true | |
| `view_columns_keep_shape` | see 5 | |
| `partial_indexes` | true | Simple predicates only. |
| `inline_references` | true | |
| `transactional_ddl` | true | |
| `first_insert_id` | false | `scope_identity()` returns the last id. |
| `text_type` | `varchar(255)` | In the allow-list; `nvarchar(255)` is not (decision 7). |
| `cast_integer` | `bigint` | |
| `cast_float` | `double precision` | |
| `uuid_as_text` | true unless the driver maps uniqueidentifier | |
| `not_null_names_table` | true | The message has `table 'db.dbo.t'`. |
| `unique_names_table` | true | `object 'dbo.t'`. |
| `functional_indexes` | false | |
| `json_as_text` | true | |
| `multi_table_writes` | false | |
| `explain_format` / `explain_options` | `None` / `""` | Refused. |

### 6.2 Cases that fail as written (mirrored SQL on the seed; each case needs the named change)

| Case | Why it fails | Fix |
| --- | --- | --- |
| Every case using `.limit()`/`.offset()` (pagination, joins with `limit`, scalar subqueries with `limit 1`) | `limit` is error 102 | Decision 2 |
| `insert_with_returning_returns_rows`, `update_and_delete_with_returning_return_rows`, `a_write_with_returning_keeps_its_changes_when_streamed` | error 102 | Decision 3 |
| `upserts_insert_update_or_skip` (`upserts_by_duplicate_key` branch) | No `on conflict` and no `on duplicate key` | The profile's two branches do not fit; the case needs a third ("none") or a Profile `upserts: None` skip |
| `recursive_and_materialized_ctes_run` | `with recursive` and `materialized` | Hook plus `materialized_ctes: false` |
| `explain_returns_the_plan_and_runs_nothing`, `explain_takes_the_format_and_options_the_database_has` | No `explain` | `explain_format: None`; the cases must skip |
| `nested_savepoints_roll_back_to_the_right_point`, `a_failed_statement_can_be_undone_with_a_savepoint`, `a_savepoint_name_cannot_carry_sql` (name check differs: 32-char limit) | release is error 102, rollback consumes | no-op release; re-save after rollback (inferred, not probed in one script) |
| `create_table_as_and_drop_table_run` | `create table .. as` error 156, `drop .. cascade` | refuse; case must skip or use `select into` |
| `alter_table_runs_the_forms_every_driver_supports` | rename column/table, `set data type`, default-constraint trap on `drop column` | per-dialect forms; add the T-SQL forms to the case |
| `create_table_runs_with_columns...` | `text`, `boolean`, `timestamp` types in the allow-list are invalid; `deferrable`, `restrict` | `text_type`, a bool type decision (decision 7) |
| `indexes_run_and_enforce_uniqueness` | single NULL in unique indexes; `if not exists` | Profile flag `unique_allows_many_nulls` (a seed-dependent assertion) |
| `a_second_statement_in_one_query_is_rejected` and the second-statement check in `a_raw_statement_creates_a_view_that_reads_back` (`cases.rs:1143`, `:1393`) | T-SQL separators are optional, a second statement runs (`select .. where id > 0 create table pwned2 (a int)` ran through `sp_executesql`; `;` also runs it) | Decision 6 |
| `a_text_default_with_a_quote_and_a_backslash_round_trips` | should pass with `N'..'` hook | verify |
| `core_values_round_trip` | `boolean`, `uuid`, `json` types in the seed | seed types (below) |
| `the_outer_db_inside_a_transaction_follows_the_connection_model` | readers block behind writers on default READ COMMITTED | harness database `READ_COMMITTED_SNAPSHOT ON` |
| `a_dropped_stream_*`, `a_dropped_long_*`, `a_dropped_*transaction*` cancellation cases | need driver attention/cancel; `KILL` otherwise | driver capability |
| `introspection_lists_tables_views_and_columns` (view shape) | see 5 | |

### 6.3 Seed and fixtures

New `MSSQL` const in `seed.rs`: types `nvarchar(255)`/`varchar(255)`, `bit`, `varbinary(max)`, `float`,
`uniqueidentifier`, `date`, `time(7)`, `datetime2(7)`, `datetimeoffset(7)`. Ids as `int identity(1,1) primary key` with
`set identity_insert t on; insert explicit ids; set identity_insert t off` (probed: the next identity continues at
max + 1; `Fixture::run` already runs seed statements on one connection, which `identity_insert` needs, and it is a
per-table, per-session switch). Per-case database isolation works and is cheap (create 90 ms, `ALLOW_SNAPSHOT_ISOLATION`

- `READ_COMMITTED_SNAPSHOT` 9 ms, drop 16 ms) and `Fixture.schema = Some("dbo")`. Mirrored versions of the join,
aggregate, window, union, recursive-CTE-without-keyword, scalar subquery with offset/fetch, `with` before insert,
update-from-join, and `insert/update/delete .. output` cases ran on the seed with the expected results; counts
needing `cast(.. as bigint)` (count is int) and `avg` needing a cast to `double precision` (5.0) are the diffs.

## 7. Decisions the plan must settle

```text
Unclear: how `limit`/`offset` map onto T-SQL. A wrong pick means a public-API reversal later or wrong rows in a set operation.

1. Translate to `order by (select null) offset 0 rows fetch next n rows only` always (limit-only gets `offset 0 rows`; no `order by` gets `(select null)`):  one rule, valid in subqueries and set operations, matches Quaint; costs: undefined order without `order by` (same as other dialects), `limit 0` is a server error 10744, a hook plus injection in the core printer.  [recommended: one rule that is correct in unions and subqueries]
2. `top (n)` when limit-only and no set operation, `offset/fetch` otherwise: shortest SQL for the common case; costs: two paths, and `top` inside a union branch limits only the branch, so a union bug is possible.
3. Refuse `limit`/`offset` and add `top()`, `fetch()` builders like Kysely: smallest core change; costs: new public API, every cross-dialect query with a limit breaks on MSSQL, conformance cases need an MSSQL branch.
4. Other: reply with the design you want
```

```text
Unclear: how `returning` maps. A wrong pick means a trigger-table surprise or a second public method nobody can drop.

1. Translate `returning` to `output inserted.x`/`deleted.x` (insert and update use `inserted.`, delete uses `deleted.`; `returning *` becomes `inserted.*`/`deleted.*`) with a printer hook for the position and the prefix:  one API across dialects, conformance returning cases pass; costs: error 334 on a table with an enabled trigger (document; Quaint and SQLAlchemy have the same trap), update-with-old-values needs a second API, a hook that rewrites column references to prefixed ones.  [recommended: Kiseri's value is one API; the trap is documented upstream]
2. Refuse `returning` and add `output()`/`output_all()` like Kysely: matches Kysely and exposes `deleted.`; costs: new public API, no cross-dialect returning, the id-readback in drivers needs a separate path.
3. Translate and also read inserted ids through `output inserted.id` in the driver (`reports_insert_id: true`): `InsertResult::insert_id` works; costs: the driver rewrites SQL, which no other driver does.
4. Other: reply with the design you want
```

```text
Unclear: supported SQL Server versions. A wrong pick means a dialect that fails on a server users run or tests that cannot run.

1. 2022 and 2025 (probe and CI on 2022, spot-check 2025):  `is distinct from`, `greatest/least`, `json_object/json_array`, `datetrunc` available; 2019 users get a documented gap; 2025 adds the `json` type and `regexp_like`.  [recommended: 2019 mainstream support ended 2025-03-01, extended to 2030-01-09; 2022 runs to 2028 (mainstream) / 2033 (extended)]
2. 2019 and later: more users; costs: no `is distinct from`, `greatest`, `json_*`, a version gate in the compiler, a second CI image (412 MB).
3. 2025 only: smallest matrix; costs: excludes the installed base.
4. Other
```

```text
Unclear: `on conflict` / upsert. A wrong pick means a half-correct MERGE (race on duplicate keys, requires `holdlock`) in the public API.

1. Refuse `on conflict`, `insert ignore`, `on duplicate key update`, `replace into`, and `merge into` (all `check_clause`):  matches Kysely (NOT_SUPPORTED); conformance upsert case needs a third branch; users write `if not exists (..) insert` or raw `merge`.  [recommended: MERGE semantics differ and are unsafe without `holdlock`; no builder exists today]
2. Compile `on conflict (cols) do update` to `merge` with `holdlock` and a `;`: closest to Postgres; costs: a new statement shape in the printer, `do nothing` has no merge form (insert-only `when not matched`), duplicate source rows error 2627, a much larger test surface.
3. Other
```

```text
Unclear: how the core printer admits the six T-SQL shapes (limit, returning, recursive, delete using, savepoint SQL, migrator create-if-not-exists). A wrong pick means a public trait growing a hook per quirk, or a second compiler to maintain.

1. Targeted hooks on `DefaultQueryCompiler` and the adapter (one default-keeping hook per shape, like `index_using_before_on`):  matches the existing design (K-rows, no printer rewrite); costs: six to eight new hook methods on a public trait (public API ask).  [recommended: the pattern the MySQL and DuckDB dialects already follow]
2. Make `Printer` overridable (a trait with a method per node):  most flexible; costs: breaks the closed-printer decision, large public surface.
3. A separate MSSQL compiler that copies the default one: no core change; costs: the duplicate drifts from every later fix.
4. Other
```

```text
Unclear: the second-statement rule in raw SQL on SQL Server. A wrong pick means a conformance case that cannot pass or a claim the library does not keep.

1. Add a Profile field (`rejects_second_statement`) and document that SQL Server separates statements by keyword, so `sql::raw` with untrusted text is unsafe exactly as on any dialect (bound values and quoted identifiers are unaffected):  honest; costs: one Profile field, a doc row, a `security-review` pass.  [recommended: no tokenizer can be exact; the product promise already limits `raw` to trusted text]
2. A T-SQL tokenizer in the driver that rejects a second statement: stronger; costs: a parser to maintain, and still bypassable by batch-level features.
3. Skip the case for this dialect without a Profile field.
4. Other
```

```text
Unclear: column types the allow-list lacks (`nvarchar`, `nvarchar(max)`, `varchar(max)`, `bit`, `uniqueidentifier`) and the ones it has that are invalid on T-SQL (`text`, `timestamp`, `boolean`, `uuid`, `json`, `serial`). A wrong pick means a dialect that cannot create a Unicode text column or a boolean without raw SQL.

1. Add the T-SQL names to the shared allow-list (`operation_node/data_type_node.rs`) and map the invalid ones in a dialect hook (`boolean` -> `bit`, `uuid` -> `uniqueidentifier`, `text` -> `nvarchar(max)`, `timestamp` -> `datetime2`): users keep portable type names; costs: a public allow-list change (ask), one hook, K-rows.  [recommended: one portable spelling; the list is validated so it stays injection-safe]
2. Leave the allow-list and let users pass raw types: no core change; costs: no portable schema code on MSSQL and the migrator needs its own type.
3. Other
```

```text
Unclear: savepoints (T-SQL has no release; rollback consumes the savepoint). A wrong pick means a transaction that cannot roll back twice to the same point or a release that silently does nothing.

1. Release is a no-op and rollback is `rollback transaction "n"` followed by `save transaction "n"`, plus a name-length check (32 characters):  the Postgres/SQLite semantics stay; costs: one extra statement per rollback, a hidden no-op (K-row), a driver-level rewrite like K138.  [recommended: matches the observable behaviour of the other dialects; the re-save is inferred from the probes and needs one verification run]
2. Refuse release (`Error::UnsupportedClause`), leave rollback consuming: simplest; costs: `Profile.savepoints` is all-or-nothing today, so the case needs a new flag, and users see a surprising second-rollback error.
3. Other
```

```text
Unclear: transaction session settings the driver sets. A wrong pick means isolation levels that leak onto the pool or errors that abort the transaction in unexpected ways.

1. Driver resets the connection on release and does not touch `XACT_ABORT` (default OFF), keeps `QUOTED_IDENTIFIER ON` and `NOCOUNT` unset; sets `READ_COMMITTED_SNAPSHOT` only in the test database:  matches tedious/Kysely defaults; costs: the user gets statement-level errors in a transaction (documented); `aborts_after_error: false`.  [recommended: matches the dialect's native behaviour and Kysely]
2. `SET XACT_ABORT ON` per connection: matches Postgres' abort-after-error; costs: changes semantics for user triggers and procedures.
3. Other
```

## 8. Candidate Kysely differences (next free row is K172)

Each is a row for "Differences with Kysely" in `.agents/docs/architecture.md`; only those the decisions above make real.

| Candidate | Concept |
| --- | --- |
| K172 | `limit`/`offset` compile to `offset .. rows fetch next .. rows only` with `order by (select null)` injected (Kysely has `top()`/`fetch()` builders and no `limit`) |
| K173 | `returning` compiles to `output inserted.x`/`deleted.x` (Kysely: `returning` refused, `output()` builder) |
| K174 | `current_schema_query` overridden (`select schema_name() as [schema]`) |
| K175 | `[ ]` identifier quoting with `]]` escaping (Kysely keeps `"`) |
| K176 | Booleans `1`/`0` and strings `N'..'` in immediates (Kysely: `true`/`false`, plain strings) |
| K177 | `with recursive` drops the keyword (Kysely: refused in its tests) |
| K178 | `delete ... using` -> `from`; Kysely refuses |
| K179 | Savepoints: `save transaction`, release no-op, rollback re-saves, name length 32 (Kysely: no release) |
| K180 | Migration lock: `sp_getapplock` polled with `@LockTimeout = 0`, resource from the table name (Kysely: constant resource, no timeout, no polling) |
| K181 | Migration table: no `if not exists`, `datetime2` timestamp, `nvarchar(max)` cast (Kysely: existence guard) |
| K182 | Introspector `has_default_value` excludes identity (Kysely includes it); the MSSQL schemas query filters system schemas |
| K183 | Refusals: `on conflict`, `insert ignore`, `replace into`, `merge into`, `for update`/`share`/`key`, `materialized`, `lateral`, `explain`, `nulls` ordering, `filter (where)`, `between symmetric`, `intersect all`/`except all`, `distinct on`, `deferrable`, `unsigned`, generated columns, JSON paths, rename forms, `set/drop not null/default` |
| K184 | `alter table` forms: single `add`, no `column` keyword, `alter column` without `type`, `drop column` with default-constraint trap documented |
| K185 | Type names (`text`, `boolean`, `uuid`, `timestamp`) mapped by a hook (Kysely passes them through) |
| K186 | Adapter flags (`supports_*`) and a Profile field for second-statement rejection (Kiseri-specific) |

## 9. Prior art (verified from fetched source, checked 2026-12-22)

| Builder | Pagination | Returning | Upsert | Booleans, placeholders |
| --- | --- | --- | --- | --- |
| Prisma quaint (`src/visitor/mssql.rs`) | limit-only -> `offset 0 rows fetch next n rows only`; with no `order by` it injects `order by 1` (`:377-400`) | `output inserted.cols` (`:32`) with `declare @generated_keys table` and a join-back (`:90-145`), insert and merge only | `on conflict do nothing` -> `merge` (`:213-225`, `:492`); `visit_upsert` unimplemented (`:530`) | `[x]` quoting (`:183`), `@P{n}` (`:535`), `1/0`, `default values` (`:440`) |
| SQLAlchemy (`dialects/mssql/base.py`) | `top n` for limit only; `offset/fetch` requires `order by` else CompileError (docs `~408-450`) | `output inserted` by default (`:896-935`), `implicit_returning=False` for trigger tables | none (3rd-party) | `true/false` -> `1/0` (`:2123`), `+` concat (`:2105`), savepoints `SAVE TRANSACTION`/`ROLLBACK TRANSACTION` (`:2337-2345`), `for_update` -> "" (`:2425`), subquery `order by` dropped without top/offset (`:2433-2445`), `identity_insert` automatic (`:1869-2018`) |
| Knex (`mssql-querycompiler.js`) | `top (n)` limit only; `offset n rows fetch next m rows only` | `select top(0) .. into #out` + `output inserted.* into #out` + `select` | `onConflict` throws "not supported for mssql" | `forUpdate` -> `with (updlock)` |
| jOOQ | adds `order by (select 0)` for offset/fetch without `order by` (issues #3388, #10934, #7467) | | | |
| TypeORM, GORM | `order by (select null) offset 0 rows fetch next 1 rows only` (TypeORM #4038) | `output ... into @table` for triggers (Microsoft docs; EF Core #27372) | | |

The common answers: offset/fetch with an injected `order by`, `output inserted`, upsert refused or `merge`, booleans
as `1/0`.

## 10. Not verified

- 2025: only version-sensitive features probed (json type and `vector` exist; `regexp_like` works in a `where` and is
  error 156 in a select list; `is distinct from`, `greatest`, `json_object`, `datetrunc` work; error numbers 2627 and
  2628 same; `create table if not exists` and `recursive` still fail). Nothing else was re-run on 2025.
- 2019: lacks `is [not] distinct from`, `greatest/least`, `json_object/json_array`, `datetrunc`, `regexp_like`; the
  rest of this note was probed on 2022.
- The 2100-parameter limit (documented, my one probe failed on a script slip); the 1000-row insert limit was
  confirmed (error 10738).
- `-2` and `-3` of `sp_getapplock`; lock timeout error 1222; savepoint re-save after rollback in a single script.
- Whether Kiseri emits a bare boolean column in `where` (needs `= 1`), and which helper writes `||`.
- tiberius and `mssql-rs` behaviour (placeholder name `@P1`, cancellation, TLS, timestamps, scope identity, reset on
  release); dependency approval is not asked here. The conformance checks that need driver capability (`a_dropped_*`,
  `reports_insert_id`) wait on that report.
- Behaviour on `amd64` emulation (Apple silicon): the timings (`slow_number`, create database) are emulated and will
  differ on native amd64.
- Docker memory: SQL Server needs at least 2 GB (set `MSSQL_MEMORY_LIMIT_MB`); the images are 412 MB (2019), 485 MB
  (2022), 478 MB (2025); `docker compose` and CI services are not designed here (`just test-mssql` is a plan item).
- Collation: `SQL_Latin1_General_CP1_CI_AS` is case-insensitive, so cases asserting case-sensitive uniqueness or
  `like` need a `Latin1_General_100_CS_AS` collation on the column or a Profile field. UTF-8 collations
  (`..._UTF8`, 2019+) let `varchar` hold Unicode.
