# Kysely's MySQL dialect against Kiseri's dialect layer (input for the v0.3.0 plan)

Researched 2026-12-20. Read-only: the repo was not edited. Scratch files are in
`scratch/`.

## 0. Evidence and method

- Kysely source: `scratchpad/kysely/`, a clone checked out at the pinned commit
  `5c32a230ee780f3392460da41f6b756d665b27f6` (`git log -1 --format=%H` printed it). Paths below
  are relative to `kysely/src/` unless they start with `test/`. The repo has no local clone of its own;
  `.agents/docs/research/kysely.md:5` names the commit.
- Kiseri tree: `main` at `1fb1f7d`, paths relative to the repo root.
- Real servers: two containers that were already running when I started (`rsch-mysql84` = MySQL
  8.4.13, `rsch-maria114` = MariaDB 11.4.14; not started by me, owned by another session). I ran
  four read-and-DDL probe scripts (`probe.sql` to `probe4.sql` and their `*.out`) in a database
  named `kiseri_probe_ca747a43`, which I created and dropped in each container (checked with
  `show databases like 'kiseri_probe%'`: empty after the second run; the containers were removed by their owner before I could check after the third and fourth, whose `drop database if exists` calls returned no error). Nothing else in either container
  was touched. A letter after "probe" is the section marker in the SQL file (`select 'F-...'`);
  bare "probe X" means `probe.sql`, and `probe2`, `probe3`, `probe4` name the other files, because
  letters repeat across files. A fact marked "(docs)" came from vendor docs fetched today;
  everything not verified is listed again in section 10.
- Kysely MySQL tests: `test/node/src/*.test.ts` (52 files; 36 hold a `mysql:` key). The
  extraction script is `extract_mysql.py`, its output `mysql_expectations.txt` (323 SQL blocks).

## 1. What Kysely's MySQL dialect is (six files, 813 lines)

| File | Lines | Content |
| --- | --- | --- |
| `dialect/mysql/mysql-dialect.ts` | 65 | `createDriver`, `createQueryCompiler`, `createAdapter`, `createIntrospector(db)` |
| `dialect/mysql/mysql-query-compiler.ts` | 101 | The only SQL differences (section 2) |
| `dialect/mysql/mysql-adapter.ts` | 39 | Two flags and `get_lock` / `release_lock` |
| `dialect/mysql/mysql-introspector.ts` | 117 | `information_schema` |
| `dialect/mysql/mysql-driver.ts` | 378 | A `mysql2` pool; `set transaction ...; begin`; `kill query` / `kill connection` through a control connection; `insertId`, `affectedRows`, `changedRows` from the OK packet |
| `dialect/mysql/mysql-dialect-config.ts` | 113 | The `mysql2` shapes (`pool`, `controlConnection`, `onCreateConnection`, `onReserveConnection`) |

Everything MySQL-specific outside those files is a node or a builder method that the default
compiler writes for every dialect (section 4). Kysely has **no MariaDB handling at all**: no source
file mentions it (`grep -rli mariadb` finds only docs: `site/docs/dialects.md:52` lists the
third-party `kysely-mariadb`; `site/docs/recipes/0001-relations.md:18` says MariaDB lacks lateral
joins, MDEV-19078). The test matrix runs `mysql:latest` only (`docker-compose.yml`
service `mysql`; `test/node/src/test-setup.ts:109-116`, `DIALECTS`).

## 2. Compiler: what `MysqlQueryCompiler` overrides, and what Kiseri has

`MysqlQueryCompiler extends DefaultQueryCompiler` overrides exactly these, and nothing else:

| Override (`mysql-query-compiler.ts`) | Effect |
| --- | --- |
| `getCurrentParameterPlaceholder` `:9-11` | `?` |
| `getLeft/RightIdentifierWrapper` `:29-35`, `sanitizeIdentifier` `:37-39` | backtick, doubled |
| `sanitizeStringLiteral` `:48-52` | `\` becomes `\\`, `'` becomes `''` (default only doubles `'`, `default-query-compiler.ts:1869-1885`) |
| `sanitizeJSONPathMemberValue` `:59-63` | `\` becomes `\\\\`, `'` becomes `''`, `"` becomes `\\"` (double escaping: JSON path grammar, then the SQL literal). Tests: `sql-injection.test.ts:99,132,210` |
| Explain wrappers `:13-27` | `explain analyze format=tree select ...` (no parentheses, `=` assignment, space delimiter) instead of `explain (analyze, format json)`; tests `explain.test.ts:100-160` |
| `visitCreateIndex` `:65-100` | `using` goes **before** `on`: ``create index `i` using hash on `t` (`c`)``; no `nulls not distinct`; `where` kept |

Kiseri's `DefaultQueryCompiler` trait (`crates/kiseri/src/query_compiler/default_query_compiler.rs:99-209`)
has these hooks only: `get_left/right_identifier_wrapper` (`:101,106`),
`get_current_parameter_placeholder` (`:111`), `sanitize_identifier` (`:119`),
`sanitize_string_literal` (`:137`), `sanitize_json_path_member` (`:145`), `append_string_literal`
(`:160`), `get_auto_increment` (`:167`), `append_immediate_value` (`:176`), `check_clause`
(`:201`), `visit_default_insert_value` (`:206`). The printer (`Printer`, `:239-246`) is private and closed:
every statement shape is hard-coded. So the hook-covered MySQL items are free (backtick, `?`,
backslash escaping, the JSON member escaping), and every structural item needs a **new hook** or a
**new node** (section 4). The SQLite and Postgres compilers are 51 and 37 lines
(`crates/kiseri-sqlite/src/dialect/sqlite_query_compiler.rs`,
`crates/kiseri-postgres/src/dialect/postgres_query_compiler.rs`), both hook-only plus `check_clause`.

### 2.1 Item-by-item (the list you gave)

"Probe" = run on MySQL 8.4.13 / MariaDB 11.4.14 (M / D below).

| Topic | Kysely MySQL | Kiseri today | Server facts |
| --- | --- | --- | --- |
| Identifier quoting | backtick, doubled (`:29-39`) | hook exists (`:101-123`); needs an override | Backtick works with `ANSI_QUOTES` on (probe W), so it is safe under any `sql_mode`. |
| Placeholders | `?` | hook (`:111`) | `limit ? offset ?` runs prepared on both (probe2 K). |
| String literal | `\` and `'` doubled | hook (`:137`); default only doubles `'` | Under `NO_BACKSLASH_ESCAPES`, `'a\\b'` returns `a\\b`: doubling is wrong there (probe X, both). See decision D8. |
| `returning` | unsupported, **not refused**: the default compiler writes it; `supportsReturning=false` only changes what `execute()` returns (`insert-query-builder.ts:1300`, `update-query-builder.ts:1201`, `delete-query-builder.ts:1105`, `merge-query-builder.ts:908`) | `returning` always written (`default_query_compiler.rs:692,743,802,837`; the clause itself `:1267`); `supports_returning` is **read nowhere** in the core (grep: only the adapters, a test, and the trait) | M: syntax error on insert, update, delete. D: insert and delete OK, update error (probe M; probe2 I). |
| `insert ... default values` | writes `default values` (`insert.test.ts:87-108` expects it for MySQL, but only compares SQL) | writes `default values` (`default_query_compiler.rs:684`) | **Error on both** (probe A). `insert into t () values ()` works on both (probe B; MySQL manual, INSERT). |
| `default` inside `values` | `default` (default hook) | `visit_default_insert_value` hook (`:206`), default `default` | OK (`insert.test.ts:832`: `values (?, ?), (?, default)`). |
| `on conflict` | written for every dialect | `on_conflict` (`:569-622`), only `OnConstraint` is a `Clause` | M and D: syntax error (probe2 G). Needs a refusal. |
| `on duplicate key update` | `OnDuplicateKeyNode` (`default-query-compiler.ts:951-954`), builder `onDuplicateKeyUpdate(update)` (`insert-query-builder.ts:932-946`); test `insert.test.ts:497` | **absent** | `values(col)` works on both; the row alias form (`as new ... new.col`) works on M only (probe K, L). `row_count()` is 2 on a changed row, 0 on an unchanged one (probe4 H). |
| `insert ignore` | `ignore()` and `orIgnore()` both set `OrActionNode('ignore')`; the default `visitOrAction` appends the bare action, so MySQL writes `insert ignore into` and SQLite's override prepends `or ` (`sqlite-query-compiler.ts:9`; `insert-query-builder.ts:430-455,470-490`; test `insert.test.ts:357-380`) | `or_ignore` etc. exist, and `insert_query` hard-codes `" or "` (`default_query_compiler.rs:645-649`); Postgres refuses `InsertOrAction` (K91) | `insert ignore` OK on both (probe J). `insert or ignore` is a syntax error. |
| `replace into` | `replaceInto` (K91, `replace.test.ts`: 5 MySQL expectations) | present; `replace` word at `:640`; SQLite and Postgres differ only by `check_clause` | MySQL native. |
| `auto_increment` | default `get_auto_increment` is already `auto_increment` | `:167-169`, default `auto_increment` (SQLite overrides) | OK. Kysely docs: `col.autoIncrement().primaryKey()`. |
| `unsigned` | `ColumnDefinitionBuilder.unsigned()` (`column-definition-builder.ts:316`), node field, compiler `default-query-compiler.ts:672` | **absent** (`crates/kiseri/src/schema/column_definition_builder.rs:2` says `unsigned` is MySQL and MSSQL only and left out; K34) | |
| `limit` / `order by` in update and delete | `UpdateQueryBuilder.limit` (`update-query-builder.ts:539-560`), `orderBy`; `DeleteQueryBuilder.limit` (`delete-query-builder.ts:806-830`), `orderBy`; compiled after `returning` (`default-query-compiler.ts:464-470,880-890`); tests `update.test.ts:585`, `delete.test.ts:160` | **absent**: `UpdateQueryNode` (`operation_node/update_query_node.rs`) and `DeleteQueryNode` (`delete_query_node.rs:9-21`) have no `order_by` or `limit` | `update ... order by ... limit ?` OK on both (probe N). |
| Multi-table `update` | `updateTable(['person', 'pet'])`: `update `person`, `pet` set ...` (`update.test.ts:618-714`) | **absent**, and K80 says it is deliberately not built; `update ... from` is the Postgres form (`update_query` `:700-749`) | `update t, u set ...` and `update t inner join u on .. set ..` OK on both (probe2 F). `update ... set ... from` error on both (probe3 B). |
| `delete` with joins and multi-table | `delete from `a`, `b` using `a` inner join ...` (`delete.test.ts:536-871`, 13 MySQL blocks); Kysely throws unless `using` is named (`default-query-compiler.ts:436`) | `delete ... using` + joins exist (`:807-843`); `delete_from(impl IntoWriteTable)` takes **one** table; no `delete a, b using` | Both forms OK on both servers (probe2 F). |
| `full join` | written | `JoinType::FullJoin` written (`:1272-1296`), no `Clause` | **Both servers misparse it**: `t full join u on ...` reads `full` as an alias and fails with `Unknown column` (probe3 A). Needs a refusal. |
| `lateral` | written; tests `join.test.ts:773-844` expect it for MySQL | `Clause::LateralJoin` (`:1277`) | M OK, **D error** (probe T, MDEV-19078). |
| `for update` variants | `forUpdate(of?)`, `forShare`, `forNoKeyUpdate`, `forKeyShare`, `skipLocked`, `noWait` all written. MySQL tests cover `for update`, `of`, `skip locked` (`select.test.ts:678-785`) and mark `for share`, `for no key update`, `for key share`, `nowait` NOT_SUPPORTED (`:882-910`, Postgres-only block) | one `Clause::RowLock` for all (`:555`); no `of` (K92) | M: `for update`, `for share`, `of t`, `nowait`, `skip locked` OK; `for no key update` error (probe F, probe2 C). D: `for update`, `nowait`, `skip locked` OK; `for share` **error** (use `lock in share mode`), `for update of t` **error**, `for no key update` error. |
| `distinct on` | written | `Clause::DistinctOn` (`:494`) | error on both (probe2 G). |
| `merge` | written; all 44 MySQL expectations in `merge.test.ts` are NOT_SUPPORTED | `Clause::MergeInto` (`:752`) | error on both (probe2 G). |
| `explain` | `explain(format?, options?)`; MySQL wrappers `:13-27`; 6 MySQL expectations in `explain.test.ts` incl. `explain replace into` and `explain analyze format=tree` | **absent** in the whole tree (`grep -ri explain crates --include='*.rs'` finds nothing; `kysely-surface-parity.md:155` lists it as small) | M: `explain format=json`, `explain analyze format=tree`, plain `explain` OK. D: `explain analyze format=tree` **error**. |
| `modifyFront` / `modifyEnd` on query builders | all four write builders and select (`insert-query-builder.ts:380-405`, `delete-query-builder.ts:843-858`; tests append `-- this is a comment`, `for update`) | only on `create table` and column definition (`schema/create_table_builder.rs:224,234`, `column_definition_builder.rs:259,269`) | |
| `$call` | `$call` / `$if` on every builder | not in Kiseri (no K-row needed for MySQL) | |
| JSON `->` / `->>` operators | the operator chain `a->'k'->>'z'` is written for every dialect; on MySQL it is meaningless (the right side of `->` must be a path). MySQL tests mark the 10 chain tests NOT_SUPPORTED and run the 10 `->$` / `->>$` ones (`json-traversal.test.ts`) | `JsonTraversal::OperatorChain` (`:1362-1372`) always written; `Clause::JsonPath` (`:1346`) refused by Postgres only | M: `doc->'$.k.z'`, `->>`, `$.arr[last]` OK (probe2 B). D 11.4: **no `->` at all**; `json_extract` / `json_unquote` only (probe2 B). MariaDB lists support from 13.1 (MariaDB docs, below). |
| JSON `last` | `.at('last')` writes `$[last]` (`json-path-builder.ts:67-80`; test `json-traversal.test.ts:241`) | `at_from_end(u32)` (`#-N`), `last` "MySQL only and not built" (K93) | |
| `json_arrayagg` helpers | `helpers/mysql.ts`: `jsonArrayFrom` = `(select cast(coalesce(json_arrayagg(json_object(...)), '[]') as json) from ... as agg)`, `jsonObjectFrom`, `jsonBuildObject` | `kiseri_sqlite::helpers`, `kiseri_postgres::helpers` (K94); none for MySQL | D: JSON is `longtext`, so `cast(.. as json)` is suspect (unverified) |
| Boolean | `true` / `false` immediates (default) | `append_immediate_value` (`:176`) writes `true` / `false` | OK on both (probe2 R). |
| Set operations | default compiler; `intersect`, `except`, `all` forms written | `Clause::IntersectAll`, `ExceptAll`, `ParenthesizedSetOperand` (SQLite only) | `intersect all` OK on both. |
| CTE | default (`with`, `with recursive`, `materialized`) | `with` (`:1213-1233`) writes `materialized` / `not materialized` | `with recursive` + window functions OK on both (probe2 M). **`materialized` is a syntax error on both** (probe3). **`with ... update` is an error on D**, OK on M (`update.test.ts:745` expects it for MySQL). |
| Aggregate `filter (where ..)` | default | written (`:416-419`), no `Clause` | **Error on both** (probe3 G). |
| `between symmetric` | default | `Clause::BetweenSymmetric` | error on both (probe3 E). |
| `create index ... using` | MySQL override puts `using` before `on` (`:65-100`) | `create_index` `:1160-1191`: `on` then `using` | `create index i on t using btree (c)` is an error on both; `create index i using btree on t (c)` and `create index i on t (c) using btree` both work (probe2 D). |
| `create index if not exists`, `drop index if exists`, `alter table add column if not exists`, `drop column if exists` | written | written (`:1160,1193,1113`) | **M error, D OK** (probe S). |
| `drop index` | `drop index `i` on `t`` | `DropIndexBuilder::on` optional (`drop_index_builder.rs:43`) | `on t` is required on both: `drop index ix3` is an error (probe2 E). |
| `modify column` | `ModifyColumnNode` (`default-query-compiler.ts:1276-1279`), `alterTable(..).modifyColumn(name, type, build)` (`alter-table-builder.ts:164,415,499`); tests `schema.test.ts:3111-3178,3669` | **absent**: `column_alteration` has add, drop, rename, alter (`:1113-1158`) | M and D: `modify column c varchar(255) not null` OK. `alter column c set not null` and `alter column c type bigint` are errors on both (probe2 E): MySQL has only `alter column c set default` / `drop default`. |
| `add index` / `drop index` in `alter table` and `index` inside `create table` | `AddIndexNode` (`default-query-compiler.ts:1771-1796`), `alterTable(..).addIndex(name)` (`alter-table-builder.ts:340`), `createTable(..).addIndex(...)` (`create-table-builder.ts:327`); 4 + 4 MySQL expectations | **absent** (`grep add_index` finds nothing; `create_table` writes columns then constraints only, `:845-883`) | OK on both (probe2 E, Q). |
| `references` inline in a column | written | `references` (`:958-977`), `column_definition` `:885-933` | **MySQL parses and ignores it: 0 foreign keys created (probe E).** MariaDB 11.4 creates the key (1 FK). Table-level `foreign key` works on both. |
| Foreign key / constraint syntax | `add constraint`, `drop constraint` | `alter_table` `:1076-1111`; `deferrable` written (`:1047`) | `alter table c drop constraint c_fk` (a foreign key) OK on both (probe R). `deferrable` is not MySQL syntax (unverified). |
| `drop table ... cascade` | written | written (`:1060-1074`) | MySQL accepts `cascade` and ignores it (the `schema.test.ts:1622` expectation is only compared as text; not probed). |
| `cast(x as text)` | data-type allow-list includes `text` | `IntoDataType` (`parser/data_type_parser.rs`), the same allow-list | Error on both (probe I, probe2 N works with `char`). MySQL casts need `char`, `signed`, `unsigned`, `decimal(p, s)`, `json`, `date`, `datetime`. |
| `offset` without `limit` | written | written (`:536-539`) | **Error on both** (probe H). SQLite also rejects it (`python3` sqlite 3.55.0: `near "1": syntax error`), so this is an existing gap on SQLite that MySQL repeats; Postgres accepts. |
| `text` column default | written | written | **M error 1101** ("BLOB, TEXT ... can't have a default value"), D OK (probe4 A). |
| `unique` / primary key on `text` | written | the conformance seed uses `text not null unique` | M error 1170 (needs a key length), D OK on `unique`, both error on a `text` primary key (probe3 Q, probe4 D). |
| Functional index `((lower(x)))` | Kysely writes parenthesized expressions | `column_expr` | M OK, **D error** (probe4 E). |
| `check` | written | written | enforced on both (probe4 B; M error 3819, D error 4025). |
| Savepoints | `parseSavepointCommand` + the dialect compiler (K22) | `transaction.rs:347-361`: `savepoint `x``, `rollback to `x``, `release savepoint `x`` | backtick-quoted names with a doubled backtick work on both (probe2 L). |
| Transaction settings | `set transaction isolation level X[, read only]` then `begin` (`mysql-driver.ts:68-90`; tests `transaction.test.ts:145`) | driver-level; `IsolationLevel::Snapshot` exists (`driver/mod.rs:66`) and is not MySQL | `set transaction isolation level read committed, read only` OK on both (probe2 J). |
| `last_insert_id` of a multi-row insert | `insertId` from the OK packet (ignored when `0`, `mysql-driver.ts:228-232`) | `QueryResult.insert_id: Option<i64>` is "the last inserted rowid" (`driver/mod.rs:121-128`); the case `insert_reports_its_counts` expects `5` for a two-row insert whose rows are 4 and 5 (`cases.rs:727-739`) | **MySQL and MariaDB return the FIRST id** of a multi-row insert (probe V: 2 of 2..4, 3 of 3..5). |
| DDL in a transaction | `supportsTransactionalDdl = false` | adapter default `false` (`dialect_adapter.rs:22`) | `create table` inside `begin ... rollback` **persisted** on both (probe Y): implicit commit. |

### 2.2 Escaping details that need the security review

- Kysely MySQL's `sanitizeStringLiteral` (`mysql-query-compiler.ts:48-52`) is the only barrier for
  `sql.lit` and column defaults. It is correct only while `NO_BACKSLASH_ESCAPES` is off (probe X
  shows the opposite). Kiseri solved the same class of problem on Postgres with `E'...'`
  (K35, D52); MySQL has no such prefix.
- Kysely's `sanitizeJSONPathMemberValue` (`:59-63`) writes four backslashes for one. Kiseri's default
  (`default_query_compiler.rs:145-157`) writes two; a MySQL compiler must override it. The MySQL
  expectations to port are `sql-injection.test.ts:99,132,156,182,210,238,266`.
- `information_schema` column names come back upper case on MySQL 8.4 (`COLUMN_NAME`) and lower
  case on MariaDB 11.4 (`column_name`) (probe C, D). Kysely casts with upper-case keys
  (`mysql-introspector.ts:106-117`) and so would break on MariaDB. Kiseri's `Row::get` is by exact
  name, so the introspector must alias every column (`as "table"` style, with backticks).

## 3. Adapter

Kysely (`mysql-adapter.ts`, `dialect-adapter-base.ts:11-29`):

| Flag | MySQL | Kiseri today |
| --- | --- | --- |
| `supportsCreateIfNotExists` | `true` (base) | **no such flag** in `DialectAdapter` (`crates/kiseri/src/dialect/dialect_adapter.rs:16-27`). The migrator always writes `create table if not exists` (`migrator.rs:309`). Kysely uses the flag only for MSSQL's sake (`migrator.ts:827-834`). |
| `supportsMultipleConnections` | `true` | **no such flag**; Kiseri's single-connection behavior is the driver's (`Profile.single_connection`). |
| `supportsTransactionalDdl` | `false` (`:10-12`) | `supports_transactional_ddl()` default `false`; read only at `migrator.rs:480`. SQLite and Postgres return `true`. |
| `supportsReturning` | `false` (`:14-16`) | `supports_returning()` default `false`, **never read** by the core. |
| `supportsOutput` | `false` | not ported (MSSQL). |

Migration lock (`mysql-adapter.ts:6-7,18-38`):

```text
LOCK_ID = 'ea586330-2c93-47c8-908d-981d9d270f9d'   (36 chars; MySQL limits a name to 64)
acquire: select get_lock(<lit LOCK_ID>, <lit 3600>)          -- result discarded
release: select release_lock(<lit LOCK_ID>)
```

- It relies on one pinned connection (`migrator.ts:548-551,574-584`: `db.connection().execute`),
  as Kiseri does (`migrator.rs:264-277`).
- Kysely **discards the return value**: `get_lock` answers `1` (taken), `0` (timeout after an
  hour) or `NULL` (error). After a timeout Kysely runs the migrations without the lock (MySQL
  manual, locking functions; probe Q shows `1`, `1`, `NULL` for acquire, release, second release).
  Kiseri's Postgres adapter turns the timeout into `MigrationError::LockTimeout` (K52,
  `postgres_adapter.rs:22-60`); a MySQL adapter must at least read the answer.
- `get_lock` is session-scoped and does not care about transactions or implicit commits (probe Q,
  Y), so it survives the DDL a migration runs. A session that ends frees it; Kiseri's dropped-run
  `KillSession` rule (`migrator.rs:251`, `crates/AGENTS.md`) applies unchanged.
- The `kysely_migration_lock` table is created on MySQL too (`migrator.ts:328`) and sits unused;
  Kiseri has no lock table (K28). Kysely's MySQL introspector hides both tables
  (`mysql-introspector.ts:60-64`); Kiseri hides `kiseri_migration` by a bound name (K71).
- Kiseri's `MigrationLock` / `renew_migration_lock` (K121) need nothing for a session lock: the
  default `renew` is a no-op, as for Postgres.
- Cancellation (driver, not adapter): `kill query <id>` / `kill connection <id>` through a control
  connection or a pool connection (`mysql-driver.ts:186-262,319-377`), with the connection id from
  `threadId` or `select connection_id()`. Kiseri's `CancelStrategy` maps to the same.

## 4. Builders and nodes: Kysely has them, Kiseri lacks them

Checked by `grep` in `crates/kiseri/src` (no hit means absent). "In Kysely's MySQL tests" counts
blocks with a real `mysql:` SQL string.

| Item | Kysely | Kiseri | Kysely MySQL tests |
| --- | --- | --- | --- |
| `ignore()` | `insert-query-builder.ts:430-455` | absent; `or_ignore` exists but writes `insert or ignore` | `insert.test.ts:357` (1) |
| `on_duplicate_key_update` | `:932-946`, node `on-duplicate-key-node.ts` | absent | `insert.test.ts:497` (1) |
| update `limit`, `order_by` | `update-query-builder.ts:539` | absent (nodes too) | `update.test.ts:585` (1) |
| delete `limit`, `order_by` | `delete-query-builder.ts:806`, `:735-760` | absent | `delete.test.ts:160` (1) |
| multi-table update | `updateTable([..])` | absent (K80) | `update.test.ts:618-714` (5) |
| multi-table delete | `deleteFrom([..]).using(..)` | absent (K80); `using` + joins exist | `delete.test.ts:536-871` (13) |
| `modify_column` | `alter-table-builder.ts:164,415,499` | absent | `schema.test.ts:3111-3178,3669` (5) |
| `add_index`, alter-table `drop_index`, create-table `add_index` | `alter-table-builder.ts:340`, `create-table-builder.ts:327` | absent; `drop_index` exists only as the top-level `DropIndexBuilder` | `schema.test.ts:1336-1419,4289-4416` (10) |
| `unsigned()` | `column-definition-builder.ts:316` | absent (K34) | `schema.test.ts:240,1486` (2) |
| `explain(format, options)` | `select/insert/update/delete` builders, `explainable.ts` | absent everywhere | `explain.test.ts` (6) |
| `modify_front` / `modify_end` on query builders | every write builder and select | absent (schema builders only) | `select.test.ts:1018`, `insert.test.ts:997`, `update.test.ts:827`, `delete.test.ts:901` (4) |
| JSON `last`, MySQL JSON helpers | `json-path-builder.ts:67`, `helpers/mysql.ts` | absent | `json-traversal.test.ts:241`, `json.test.ts` (5) |
| `for update of table` | `forUpdate(of?)` | absent (K92) | `select.test.ts:704,758` (2) |
| `create table ... partition by ..` | `modifyEnd(sql`partition by key (..)`)` | `modify_end` exists, so it works through raw | `schema.test.ts:1307` (1) |
| `straight_join`, index hints (`use index`), `sql_calc_found_rows`, `top`, `fetch` | **not in Kysely** | absent | none |

`replace_into` and `or_*` already exist (K91), as do `using` in a delete, joins after `update ... from`,
and `ParseJsonResults`. The `Clause` enum is `#[non_exhaustive]` (`default_query_compiler.rs:20-21`),
so new variants do not break a dialect that has a `_` arm.

K34 (`architecture.md:82`) states the schema builders are "only what SQLite or Postgres can run",
and K80 (`:128`) says MySQL forms of update and delete are "not built". v0.3.0 reverses both; each
needs its K-row rewritten in the commit that adds the builder.

## 5. Introspector

Kysely (`mysql-introspector.ts`):

```sql
-- getSchemas
select schema_name from information_schema.schemata
-- getTables
select columns.COLUMN_NAME, columns.COLUMN_DEFAULT, columns.TABLE_NAME, columns.TABLE_SCHEMA,
       tables.TABLE_TYPE, tables.ENGINE, columns.IS_NULLABLE, columns.DATA_TYPE, columns.EXTRA,
       columns.COLUMN_COMMENT
from information_schema.columns as columns
inner join information_schema.tables as tables
  on columns.TABLE_CATALOG = tables.TABLE_CATALOG and columns.TABLE_SCHEMA = tables.TABLE_SCHEMA
 and columns.TABLE_NAME = tables.TABLE_NAME
where columns.TABLE_SCHEMA = database()            -- only the current database
  [and columns.TABLE_NAME != 'kysely_migration' and columns.TABLE_NAME != 'kysely_migration_lock']
order by columns.TABLE_NAME, columns.ORDINAL_POSITION
```

Mapping: `isView = TABLE_TYPE === 'VIEW'`; `isForeign = ENGINE === 'FEDERATED'`; `schema =
TABLE_SCHEMA` (the database name); `isAutoIncrementing = EXTRA` contains `auto_increment`;
`hasDefaultValue = COLUMN_DEFAULT !== null`; `isNullable = IS_NULLABLE === 'YES'`; `dataType =
DATA_TYPE` (`int`, `varchar`); `comment` empty string becomes undefined. Test: `introspect.test.ts:60-67,326-...`.

Kiseri's trait (`crates/kiseri/src/introspection/mod.rs:27-37`) fits: `get_schemas`, `get_tables(options)`
with `DatabaseMetadataOptions { with_internal_tables, migration_table }` (K71), and `ColumnMetadata`
has `data_type_schema`, `comment`, `is_auto_incrementing`. Points for a MySQL implementation:

- Alias every column to lower case (section 2.2). Hide the migration table by a bound name
  (`and columns.table_name != ?`; K71 allows `schema.table`, where MySQL's schema is the database).
- **MariaDB 11.4 returns `COLUMN_DEFAULT` as the text `NULL` for a nullable column with no default**
  (`column_default is null` is 0 and `= 'NULL'` is 1; probe A of probe2). MySQL 8.4 returns SQL
  NULL. So Kysely's `COLUMN_DEFAULT !== null` is wrong on MariaDB: every nullable column reads as
  having a default. An expression default on MariaDB is also stored as text. Needs a flavor-aware rule.
- `Migrator::read_status_rows` uses `current_schema()` (`migrator.rs:655-662`); MySQL's is
  `database()`, which is NULL when the connection selected no database.
- The migration table's `schema` is a database on MySQL; `get_schemas()` lists every database,
  including `mysql`, `sys`, `information_schema` (`introspect.test.ts:60-67`).
- `schema:generate` (CLI, K111) needs a MySQL type map (`schema/types.rs`); `JSON` is `json` on
  MySQL and `longtext` on MariaDB (probe P).

## 6. What breaks today for MySQL (Kiseri tree)

### 6.1 Core (`kiseri`)

1. **The migrator is not portable** (`crates/kiseri/src/migration/migrator.rs`):
   - `read_applied` writes `select "name", ... cast("executed_at" as text) ...` (`:326-327`): `"` is a
     string literal on MySQL by default (the query returns constants) and `cast(.. as text)` is a
     syntax error (probe I).
   - `record` writes `insert into .. ("name", "version", ...)` (`:574`) and `delete .. where "name" =`
     (`:596`): same quoting problem.
   - `current_schema()` (`:655-662`): not a MySQL function.
   - `ensure_table` (`:305-318`) uses `timestamp not null` for `executed_at`: valid, but a MariaDB or
     MySQL `timestamp` column without `explicit_defaults_for_timestamp` can get an implicit
     `default current_timestamp on update current_timestamp` (unverified; `show create table m`
     ran in probe3 P but its output was cut in my grep).
   - `supports_transactional_ddl()` is `false` for MySQL, so `run_step` (`:526-553`) skips the
     transaction: a migration with two statements that fails after the first leaves the first
     applied and **no row**; the next run replays it. This is Kysely's behavior; K30 (a transaction
     per migration, row inside) cannot hold. `ddl_runs_inside_a_transaction...` and
     `a_failing_migration_leaves_no_row_and_no_ddl` cannot pass as written (section 6.2).
2. **`returning`**: written for every dialect; nothing consults `supports_returning`
   (`default_query_compiler.rs:692,743,802,837`; the clause itself `:1267`). `insert_with_returning_returns_rows` and 3 other
   cases use it (6.2).
3. **`on_conflict`** has no `Clause`, so MySQL would send invalid SQL.
4. **`default values`** (`:684`) is invalid on both MySQL and MariaDB.
5. `insert_query` hard-codes `or ` (`:645-649`) and the `insert`/`replace` word, `create_index` the
   `on ... using` order (`:1160-1191`), `delete_query` / `update_query` the clause lists, `alter_table`
   the alteration list: new hooks or nodes are needed (decision D2).
6. `QueryResult.insert_id` is documented as the last row id (`driver/mod.rs:121-128`); MySQL gives the first.
7. `Value` has no unsigned 64-bit variant (`value.rs:10-50`): `bigint unsigned` above `i64::MAX`
   and `insert_id` of a `bigint unsigned` key cannot be read (driver-level; unverified how a driver would map it).
8. `UpdateResult` has `num_updated_rows` only (`query_builder/results.rs`, K13); Kysely's
   `numChangedRows` (`update-result.ts`, `database-connection.ts:75`) is MySQL's `changedRows`.

### 6.2 `kiseri-conformance` (`crates/kiseri-conformance/`)

`Profile` (`src/harness.rs:12-60`) has `reports_insert_id`, `native_value_types`, the three error
codes, `single_connection`, `transaction_settings`, `aborts_after_error`, `temp_tables`,
`ignore_query_finishes`, `migration_lock`, `endless_number`, `slow_number`. There are 113 cases plus
3 gated (`src/lib.rs:20-139`), and a seed per dialect (`seed::SQLITE`, `seed::POSTGRES`,
`src/seed.rs`; a MySQL seed is needed, and it cannot reuse the SQLite text: `text ... unique`
fails on MySQL (error 1170), `text` defaults fail on MySQL (error 1101), a check on `year` needs
8.0.16+). Cases that fail on MySQL or MariaDB as written, and the field each would need (D66, D75 T4:
a field, never a skip):

| Case (file:line) | Why it fails | Field it needs |
| --- | --- | --- |
| `insert_with_returning_returns_rows` `cases.rs:743`; `update_and_delete_with_returning_return_rows` `:781`; `insert_from_a_select_copies_rows` `:220` (`.returning("label")`); `a_write_with_returning_keeps_its_changes_when_streamed` (`cases/stream.rs`) | `returning` | a returning field (none / insert+delete / all) |
| `upserts_insert_update_or_skip` `cases.rs:245-305` | `on conflict` | an upsert field (`on conflict` vs `on duplicate key update`) |
| `insert_reports_its_counts` `:714-740` | `insert_id` of a multi-row insert is the first id on MySQL | `reports_insert_id` must say first or last |
| `create_table_runs_with_columns_defaults_and_constraints` `cases/schema.rs:36-86` | inline `references` is ignored on MySQL (no FK error), `text` default and `unique (name)` on `text` fail | a foreign-key-on-column field; or the case uses types both accept |
| `a_text_default_with_a_quote_and_a_backslash_round_trips` `cases/schema.rs:10-35` | `text` default; `insert ... default_values` | a `default values` field and a text-default field |
| `ddl_runs_inside_a_transaction_and_rolls_back_with_it` `cases/schema.rs:233`; `a_failing_migration_leaves_no_row_and_no_ddl` `cases/migration.rs:262`; `a_rust_migration_rolls_back_with_its_transaction...` `:520`; `a_failing_seed_rolls_back...` (seeds are DML, unaffected) | no transactional DDL | a `transactional_ddl` field (the adapter flag already says it) |
| `indexes_run_and_enforce_uniqueness` `cases/schema.rs:~190-232` (`column_expr(raw("(lower(last_name))"))`) | functional index: error on MariaDB | a functional-index field |
| `window_functions_...`, `recursive_and_materialized_ctes_run` `cases.rs` | `materialized` is a syntax error on both | the case must not use it, or a field |
| `introspection_*` and `the_migration_table_has_the_recorded_columns` | type names (`int`, `varchar`, `bigint`), `schema` is a database | assertions already read the fixture's schema; type names may differ (check) |
| `transaction_settings_follow_the_profile` | `IsolationLevel::Snapshot` is not a MySQL level | likely covered by `transaction_settings` |
| `a_dropped_long_query_is_interrupted`, `endless_number`, `slow_number` | dialect text | MySQL: `sleep(..)` or a recursive CTE; a text field each |
| `a_second_statement_in_one_query_is_rejected` `:976,1168` | MySQL accepts it only if the client enables multi-statements (Kysely's tests set `multipleStatements: true`, `test-setup.ts:150-163`); a Kiseri driver must keep it off | none (driver rule) |
| every case that quotes or aliases | none (the builders quote) | none |

The Kiseri compile tests that carry per-dialect SQL sit in `crates/kiseri/tests/` (D65 last
paragraph: `query_builder.rs`, `query_compiler.rs`, `ddl_compiler.rs`, `kiseri_instance.rs`,
`migrator_compile_only.rs`); a MySQL arm is added to the same macros, and `kiseri` would take
`kiseri-mysql` as a path-only dev-dependency (D65).

### 6.3 CLI (`kiseri-cli`)

`Engine` has two variants (`session.rs:18-27`; 27 `Engine::` uses). A MySQL engine needs the `mysql://`
(and `mariadb://`) scheme in `url.rs`, a `database:create` / `drop` path (MySQL has no `postgres`
maintenance database; connect without a database), `migration:fresh` with `foreign_key_checks = 0`,
the `schema:generate` type map, and the "local host" rule for the destructive guard (K61). The
existing `url.rs:504-548` tests already mask `mysql://` URLs.

## 7. MariaDB: where it departs from MySQL

Kysely has none (section 1). Verified differences between MySQL 8.4.13 and MariaDB 11.4.14 that the
compiler or introspector sees (probes; `docs` = the MariaDB 11.8 vs MySQL 8.0 page,
`mariadb.com/docs/server/editions-and-compatibility/comparisons-with-other-databases/incompatibilities-and-feature-differences-between-mariadb-11-8-and-mysql-8`,
fetched 2026-12-20):

| Feature | MySQL 8.4 | MariaDB 11.4 |
| --- | --- | --- |
| `returning` | none | insert, delete, replace; **not update** (docs list DELETE, INSERT, REPLACE; MariaDB's migration guide says UPDATE from 13.0, third-hand) |
| `->` and `->>` | yes (`[last]` too) | no (docs: MDEV-13594, added in 13.1) |
| JSON type | native `json` | alias of `longtext` (probe, docs) |
| `lateral` | yes (8.0.14+) | no (MDEV-19078) |
| `for share` | yes | **no**; `lock in share mode` |
| `for update of t` | yes | no |
| `with ... update` | yes | no |
| `materialized` CTE | no | no |
| `alter .. if [not] exists`, `create index if not exists` | no | yes |
| inline column `references` | parsed and **ignored** | creates the foreign key |
| `COLUMN_DEFAULT` for a nullable column | SQL NULL | the text `NULL` |
| `information_schema` column names | upper case | lower case |
| functional index `((expr))` | yes | no |
| `explain analyze format=tree` | yes | no |
| `insert .. as new on duplicate key update .. new.c` | yes | no (`values(c)` works on both) |
| `delete from t as a` | yes | no |
| `text` column literal default | no (1101) | yes |
| `unique` on `text` | no (1170) | yes |
| `get_lock` name length | 64 max | no limit hit at 65 (probe4 I) |

Same on both: `insert ignore`, `replace into`, `on duplicate key update ... values(c)`,
`limit` / `order by` in update and delete, multi-table update and delete, `modify column`,
`add index`, `drop constraint <fk>`, `get_lock`, `set transaction`, `intersect all`, window
functions, `with recursive`; and the common errors: `default values`, `on conflict`, `full join`,
`filter (where ..)`, `between symmetric`, `cast(.. as text)`, `offset` without `limit`,
`alter column .. set not null` / `type`, `for no key update`, `merge`, `distinct on`.

## 8. Kysely's MySQL test surface (what a Kiseri port can copy)

- `grep -c 'mysql:'` over `test/node/src` finds 576 lines in 36 files. Of them 324 are `mysql: {
  sql, parameters }` blocks (SQL expected), 232 are `mysql: NOT_SUPPORTED`, 4 are `mysql: [`
  (transaction statement lists, `transaction.test.ts:145,194`, `controlled-transaction.test.ts:662,726`),
  and the rest are config or scalar values (`test-setup.ts:150,189,210`).
- Largest: `schema.test.ts` 76 SQL + 71 NS; `select.test.ts` 28 + 15; `where.test.ts` 27 + 0;
  `delete.test.ts` 19 + 18; `join.test.ts` 16 + 3; `aggregate-function.test.ts` 15 + 7;
  `insert.test.ts` 14 + 9; `update.test.ts` 13 + 12; `json-traversal.test.ts` 10 + 10;
  `merge.test.ts` 0 + 44 and `with-schema.test.ts` 0 + 22 (all NOT_SUPPORTED).
- MySQL-only tests (`sqlSpec === 'mysql'` guards): 36 in `schema.test.ts` (partition, `index`, `modify
  column`, `unsigned`, `drop temporary table`, ...), 9 in `update.test.ts` (multi-table), 7 in
  `controlled-transaction.test.ts`, 7 in `select.test.ts`, 5 in `json-traversal.test.ts`, plus
  `replace.test.ts` (5 blocks) and `explain.test.ts` (6).
- The injection tests (`sql-injection.test.ts`, 7 MySQL blocks) are the template for the
  `security-review` gate on `sanitize_string_literal` and `sanitize_json_path_member`.

## 9. Decisions this raises (Kysely is silent or Kiseri has no rule)

Each says what is open, the options, and a recommendation. "K-row" = an entry in "Differences with
Kysely" (`architecture.md:43-169`) that the owner's rule creates.

**D1. Crate and dialect shape (hard to undo: a crate name).** The doc pages say "MySQL (planned)" and
"MariaDB (planned), likely sharing the MySQL dialect"
(`docsite/docs/0.x/en/guide/drivers/official/mysql.md`, `mariadb.md`).

1. One crate `kiseri-mysql` with `MysqlDialect` and a flavor (`MysqlDialect::mariadb(driver)`), one
   compiler type that branches on the flavor. Smallest surface; branches in the compiler.
2. One crate, two dialect types (`MysqlDialect`, `MariadbDialect`), one shared compiler core and
   two `Profile`s. [recommended: section 7 shows 15 divergences, including `returning`, `for share`,
   `lateral`, JSON `->`, so a flag-less single compiler would emit invalid SQL for MariaDB, and one
   crate keeps one driver and one dependency set.]
3. Two crates. Duplicates the driver; D1 ("one crate each, no feature merge") argues for crates by
   wrapped library, and both would wrap the same library.
4. Treat MariaDB as MySQL (Kysely). Cheapest, and the Kysely-faithful choice, but 15 verified
   differences ship as runtime errors.

**D2. How MySQL-only SQL gets into the printer.** The `Printer` is closed (`default_query_compiler.rs:246`).

1. New hooks on `DefaultQueryCompiler` for each divergence (`insert` keyword, `default values`,
   `create index` order, an `update` / `delete` tail, explain wrappers) plus new nodes for
   `on duplicate key update`, `modify column`, `add index`, `limit` / `order by` in update and delete. [recommended: Kysely's own shape, and the existing K81 pattern.]
2. One `trait MysqlPrinter` or a second printer in the new crate (needs the printer public: a `pub`
   decision).
3. Raw-SQL escape hatches only (`modify_end`) for the rare forms. Does not cover the common ones.

**D3. Refusals (K81 extension).** Kysely writes the clause and lets the server fail; Kiseri refuses
at `compile()` (K81). New `Clause` variants are needed (a public API change, ask-first):
`OnConflict`, `Returning` (MySQL all; MariaDB update only), `FullJoin`, `AggregateFilter`,
`MaterializedCte`, `UpdateFrom`, `JsonOperatorChain` (MySQL and MariaDB refuse `->`/`->>` chain;
Postgres refuses `JsonPath` today), `KeyRowLock` (`for no key update`, `for key share`), `ForShare`
(MariaDB), `RowLockOf` (if `of` is built), `DefaultValues` (if the owner picks refusal in D5),
`OffsetWithoutLimit`, `ExplainAnalyze`, `DeleteAlias`, `WithBeforeUpdate`, `IfExists` / `IfNotExists`
DDL forms (MySQL), `FunctionalIndex` (MariaDB), `Deferrable`, `NullsNotDistinct`.

1. Add the variants and refuse in the MySQL compiler. [recommended: it is the K81 rule, and each is
   a one-line `check_clause` arm; the list above is the verified part and each gets a K-row.]
2. Refuse only what Kysely tests mark NOT_SUPPORTED (smaller), and let the rest reach the server.
3. Refuse nothing (Kysely), rely on the database error (`DatabaseError` kind `Other`).

**D4. `returning` and `supports_returning`.** The flag is read nowhere in Kiseri. Options:

1. MySQL refuses `returning` (Clause), MariaDB refuses on update only, and the adapter flag stays
   informational. [recommended]
2. Make the builders read `supports_returning` (Kysely's `execute` branch, `insert-query-builder.ts:1300`),
   which changes K12.
3. Pass through.

**D5. `insert ... default values`.** Invalid on both servers (probes), but Kysely emits it and its test
only compares text (`insert.test.ts:87-108`). Options:

1. A hook that writes `() values ()` on MySQL and MariaDB. [recommended: valid on both, one K-row.]
2. Refuse (`Clause::DefaultValues`).
3. As Kysely.

**D6. `insert ignore`, `or_*` and `on conflict` on MySQL.**

- (a) Kysely maps both `ignore()` and `orIgnore()` to `insert ignore`, `orReplace` to `insert replace`
  (invalid; `replace into` is separate). Options: add `ignore()` and map `or_ignore()` to it on MySQL
  [recommended: Kysely's own "avoid a footgun" note, `insert-query-builder.ts:468-470`]; or refuse `or_*` and
  add only `ignore()`; the other `or_*` stay refused.
- (b) `on_conflict` on MySQL: refuse (D3) and point to `on_duplicate_key_update` [recommended]; or translate
  `on conflict (cols) do update set` to `on duplicate key update` (the conflict target is ignored by
  MySQL, so it changes meaning); or pass through.
- (c) The row-to-insert reference: `values(col)` (both servers, deprecated by MySQL 8.0.20 per MySQL's
  notes; not re-verified today) or the alias form (MySQL only). Kysely writes whatever the user
  gives (`sql`values(col)``). Options: document `eb.fn_().call("values", ..)` [recommended: runs on both], or add
  a typed `excluded`-like helper.

**D7. Builder scope for v0.3.0 (reverses K34 and K80 in part).** From section 4, in
the order of the number of Kysely MySQL tests: `delete` multi-table + `using` joins (13), `schema`
`add_index` / `drop_index` / create-table index (10), multi-table `update` (5), `modify_column` (5),
`explain` (6, new on every dialect), `unsigned` (2), update and delete `limit` / `order_by` (2),
`ignore` (1), `on_duplicate_key_update` (1), `modify_front` / `modify_end` on query builders (4),
JSON `last` and MySQL helpers (5), `for update of` (2). Options:

1. Everything Kysely tests for MySQL. Largest; touches the builders of three dialects (`explain`, `modify_*`).
2. The write-path core: `ignore`, `on_duplicate_key_update`, update / delete `order_by` + `limit`,
   `modify_column`, `unsigned`, `add_index` / `drop_index`, and the compiler items of section 2.
   Defer multi-table update / delete, `explain`, `of`, helpers. [recommended: that is what a
   migration-and-CRUD user needs, and it keeps the cross-dialect `explain` for its own plan.]
3. Compiler and dialect only, no new builder: users reach MySQL syntax through raw SQL. Contradicts
   "MySQL users need" and the docsite page promise.
`straight_join`, index hints, and `sql_calc_found_rows` are not in Kysely; adding them is "an
invented rule" and needs an owner pick (recommend: out).

**D8. String-literal escaping and `sql_mode` (security).** Immediate text (`sql::lit`, `default_to`,
partial-index conditions) is written into the SQL. Doubling `\` is right only without
`NO_BACKSLASH_ESCAPES` (probe X). Options:

1. The driver sets `sql_mode` at connect (strip `NO_BACKSLASH_ESCAPES`), and the compiler doubles
   `\` and `'` as Kysely does. [recommended: same as Kysely plus a guarantee; relies on nothing
   resetting `sql_mode` mid-session.]
2. Write text immediates as hex (`_utf8mb4 0x...` or `x'..'` with `convert`), which no mode changes.
   Safe, unreadable SQL, and it changes the snapshot text.
3. Refuse text immediates on MySQL (`Error::InvalidImmediateValue`), values only as parameters.
   Breaks column defaults and `sql::lit`.
A `security-review` pass is required before this claims done. `ANSI_QUOTES` is harmless because
identifiers use backticks.

**D9. Migrator portability.** Four sites hard-code `"` (`migrator.rs:326-327,574,596`) and one
uses `cast(.. as text)` and `current_schema()`. Options:

1. Build those statements from nodes (select, insert, delete, with `Identifier` nodes and a `varchar` /
   `char` cast chosen by a hook), so the dialect's quoting applies. [recommended: the
   `SELECT` already has a node form; it also fixes the same problem for any later dialect.]
2. Add adapter methods (`migration_table_sql(..)`) per dialect: more `pub` surface.
3. Keep raw text and make MySQL's `sql_mode` include `ANSI_QUOTES` (the driver sets it). Fragile, and
   `cast(.. as text)` still fails.

**D10. No transactional DDL (K30).** Kysely runs MySQL migrations with no transaction (the lock and the
row are separate). Options:

1. As Kysely: no transaction when the adapter says `false`; a failed migration may leave partial
   DDL and no row; document it, and recommend one statement per file. [recommended]
2. Still wrap the row insert and the DML in a transaction (the DDL implicit-commits it, so the
   guarantee is false for a mixed migration; do not).
3. Record the row first (a `running` state) and flip it after; needs a column (migration table
   schema, hard to undo).
The conformance field is `transactional_ddl` (D66; K46 says SQLite already differs from Kysely).

**D11. Migration lock.** `get_lock` is blocking; Kysely's result is unread.

1. Poll `get_lock(name, 0)` with a short `select sleep(0.1)` between tries, an hour at most, read the
   `1` / `0` / `NULL` answer, `LockTimeout` after an hour: one rule with K52, and a visible failure on
   `NULL`. [recommended]
2. One `get_lock(name, 3600)`, but read the answer and map `0` and `NULL` to `LockTimeout` /
   `Error`. Simpler; blocks the pinned connection for an hour, which `KillSession` already cuts.
3. Kysely: ignore the answer. No (the run continues without the lock after an hour).
The lock name must stay at or below 64 characters on MySQL.

**D12. Profile fields.** A field per verified difference, never a skip (D66, D75 T4):
`returning` (none / insert+delete / all), `upsert` (`on conflict` / `on duplicate key`),
`transactional_ddl`, `default_values`, `inline_foreign_keys`, `insert_id_of_multi_row` (first / last),
`text_defaults`, `unique_text`, `functional_indexes`, `materialized_cte`, `endless_number`,
`slow_number`. Options: add them (needs K-rows or a "no record, new difference" note as T4 does);
or write the cases against types both flavors accept (`varchar(255)`) so fewer fields exist
[recommended for the type-driven ones: `text` becomes `varchar` in the MySQL seed and a few cases];
or give MySQL its own case list (rejected by D66's "one suite").

**D13. Result counts (K13).** MySQL reports `changedRows` and `affectedRows`; the client flag
`FOUND_ROWS` decides whether an update counts matched or changed rows; `on duplicate key update` counts
2 for a changed row (probe4 H). Options: keep `num_affected_rows` only and pin the driver's flag
(the driver crate decides) [recommended, and state the flag in a K-row]; or add `num_changed_rows` to
`QueryResult` and `UpdateResult` (a `pub` field; K13 is then reversed). `insert_id` first-vs-last
(6.1) needs a doc change in `driver/mod.rs` or a second field.

**D14. `offset` without `limit`.** Invalid on SQLite (3.55.0) and on both MySQL servers; Postgres accepts.
Options: leave (an existing gap, errors at the database) [no worse]; write `limit 18446744073709551615`
before it on MySQL and `limit -1` on SQLite via a hook; or refuse in `compile()`. Recommend a
separate issue (it affects SQLite today) in `.agents/docs/issues/`, not a v0.3.0 blocker.

**D15. Introspector flavor rule.** MariaDB's `COLUMN_DEFAULT` text `NULL`, lower-case names, `longtext`
for `json`. Options: one introspector reading the server version (`select version()` contains
`MariaDB`) [recommended with D1.2: the flavor is known at dialect construction, so no query];
or two introspectors (more code).

**D16. Driver, not covered here.** The Rust driver choice (`sqlx-mysql`, `mysql_async`, MariaDB's own
connector) is roadmap DR-5's "first move" (`roadmap-00002-database-drivers.md:106-113`) and needs the
dependency research the rules require (version, license, maintenance, size, dependency count); I did
not do it. Dialect-relevant constraints on it: prepared statements for `limit ?` (probe2 K), a
bounded cancel through `kill query` (as Kysely), no multi-statement flag (6.2), `FOUND_ROWS` (D13),
`sql_mode` at connect (D8), a pool `Runtime` like Postgres's (K73), `begin` and `savepoint` through
the text protocol if the library cannot prepare them (unverified).

## 10. Unverified

- MariaDB `UPDATE ... RETURNING` from 13.0 (third-hand); 11.4 refuses it (probe).
- `cast(.. as json)` on MariaDB; Kysely's `jsonArrayFrom` helper (`helpers/mysql.ts:63-66`) was
  not run on either server.
- `within group`, `count(t.*)` (Kiseri's `Clause::WithinGroup`, `TableWildcardArgument`) on MySQL and MariaDB:
  expected unsupported, not probed.
- `deferrable`, `nulls not distinct` on a MySQL constraint: expected errors, not probed.
- `drop table .. cascade` accepted and ignored on MySQL (documented in the Kysely test only).
- `timestamp not null` implicit defaults in the migration table on MySQL and MariaDB (output not read).
- `VALUES()` deprecation in MySQL 8.0.20 (MySQL manual, INSERT ... ON DUPLICATE KEY UPDATE; the
  page fetched today did not state it).
- MySQL `LAST_INSERT_ID()` first-id behavior: observed (probe V), manual not quoted.
- MariaDB `VALUE()` vs `VALUES()` rename (docs): `values(col)` worked on 11.4 (probe K).
- Whether text-protocol `begin` / `savepoint` are preparable on MySQL; driver-dependent.
- Behavior on MySQL 8.0, 9.x, MariaDB 10.x, and 13.x: only 8.4.13 and 11.4.14 were run. The minimum
  versions (MySQL 8.0.13 for functional indexes, 8.0.14 for `lateral`, 8.0.16 for `check`; MariaDB
  10.5 for `returning`, 10.6 for `skip locked`) come from memory and the vendor docs and need a
  decision on the supported floor (the way D70 sets Postgres's).

## 11. Files

- Kysely MySQL dialect: `scratchpad/kysely/src/dialect/mysql/*.ts`.
- Kysely default compiler spots: `scratchpad/kysely/src/query-compiler/default-query-compiler.ts`
  lines 305-390 (insert), 394-470 (delete), 811-890 (update), 951-1010 (on duplicate, create index),
  1240-1290 (alter column, modify column), 1509-1535 (explain), 1670-1730 (json), 1771-1796 (add index).
- Kiseri: `crates/kiseri/src/query_compiler/default_query_compiler.rs`,
  `crates/kiseri/src/dialect/{dialect,dialect_adapter}.rs`, `crates/kiseri/src/introspection/mod.rs`,
  `crates/kiseri/src/migration/migrator.rs`, `crates/kiseri-conformance/src/{harness,seed,lib,cases}.rs`,
  `crates/kiseri-sqlite/src/dialect/`, `crates/kiseri-postgres/src/dialect/`,
  `.agents/docs/architecture.md` (K13, K22, K28, K30, K34, K45, K52, K71, K80, K81, K90-K94, K121; D1, D24, D26,
  D52, D54, D65, D66, D70, D75).
- Probe inputs and outputs: `scratchpad/probe{,2,3,4}.sql`, `scratchpad/probe{,2,3,4}-{mysql84,maria114}.out`.
