# Kysely: architecture map for the port

updated: 2026-12-11T23:00:00+07:00

Read from Kysely `0.29.9` plus `master`, commit `5c32a230ee780f3392460da41f6b756d665b27f6` (2026-12-10; 42 `src` files past the `v0.29.9` tag `51221fb1`), and kysely-ctl `0.22.0`, commit `466d8365587793c0a25bf3ac4c1fa4a9b6e3e7cd` (2026-11-24). Paths are relative to `kysely/src/` unless stated. Re-clone with `git clone --depth 1 https://github.com/kysely-org/kysely` and check out the commit before porting a file.

## Layers

```text
Kysely<DB> / QueryCreator (kysely.ts, query-creator.ts)
  └─ builders (query-builder/*, schema/*)        immutable; each call returns a new builder
       └─ OperationNode tree (operation-node/*)  frozen objects with a `kind` discriminant
            └─ plugins: transformQuery (plugin/*, on OperationNodeTransformer)
                 └─ QueryCompiler.compileQuery -> CompiledQuery { sql, parameters, query, queryId }
                      └─ QueryExecutor -> ConnectionProvider -> Driver -> DatabaseConnection
                           └─ plugins: transformResult on QueryResult
```

| Type | File | Shape |
| --- | --- | --- |
| `Dialect` | `dialect/dialect.ts` | `createDriver`, `createQueryCompiler`, `createAdapter`, `createIntrospector(db)` |
| `Driver` | `driver/driver.ts` | `init`, `acquireConnection`, `releaseConnection`, `begin/commit/rollbackTransaction(conn, {accessMode, isolationLevel})`, savepoint hooks, `destroy` |
| `DatabaseConnection` | `driver/database-connection.ts` | `executeQuery(cq) -> QueryResult { rows, numAffectedRows?, numChangedRows?, insertId? }`, `streamQuery(cq, chunkSize)` |
| `DialectAdapter` | `dialect/dialect-adapter.ts`, `dialect-adapter-base.ts` | `supportsCreateIfNotExists`, `supportsMultipleConnections`, `supportsTransactionalDdl`, `supportsReturning`, `supportsOutput`; `acquireMigrationLock` / `releaseMigrationLock` |
| `QueryCompiler` | `query-compiler/query-compiler.ts` | `compileQuery(RootOperationNode, QueryId) -> CompiledQuery` |
| `DefaultQueryCompiler` | `query-compiler/default-query-compiler.ts` (~1,980 lines) | A visitor over every node with protected hooks dialects override |
| `DatabaseIntrospector` | `dialect/database-introspector.ts` | `getSchemas`, `getTables` -> `TableMetadata { name, schema, isView, columns }` |
| `QueryExecutor` | `query-executor/*` | Holds adapter and plugins; `transformQuery`, `compileQuery`, `executeQuery`, `stream` |
| `KyselyPlugin` | `plugin/kysely-plugin.ts` | `transformQuery`, async `transformResult` |
| `OperationNodeTransformer` / `Visitor` | `operation-node/operation-node-transformer.ts`, `operation-node-visitor.ts` | Generic rewrite and walk |
| `sql` tag / `RawBuilder` | `raw-builder/sql.ts`, `raw-builder.ts` | `sql.ref`, `sql.id`, `sql.table`, `sql.lit`, `sql.val`, `sql.raw`, `sql.join` |
| `ExpressionBuilder` (`eb`) | `expression/expression-builder.ts` | `eb(lhs, op, rhs)`, `and`, `or`, `not`, `exists`, `between`, `case`, `cast`, `ref`, `val`, `lit`, `fn`, `selectFrom` |

`parser/*` (~33 files) turns user arguments (`'wizard as w'`, `'w.first_name'`, operators) into nodes. `driver/runtime-driver.ts` adds lazy init and logging and serializes access through `driver/connection-mutex.ts` when the adapter reports one connection.

## Operation nodes

About 100 `OperationNodeKind`s in `operation-node/operation-node.ts`:

| Category | Nodes |
| --- | --- |
| Root queries | SelectQuery, InsertQuery, UpdateQuery, DeleteQuery, MergeQuery, Raw, Explain |
| Clauses | From, Selection, SelectAll, SelectModifier, Where, Having, GroupBy(Item), OrderBy(Item), Limit, Offset, Fetch, Top, Join, On, Using, Returning, Output, Values, ValueList, PrimitiveValueList, ColumnUpdate, DefaultInsertValue, OnConflict, OnDuplicateKey, OrAction, With, CommonTableExpression(Name), SetOperation, Matched, When |
| Expressions | BinaryOperation, UnaryOperation, Operator, And, Or, Parens, Value, Tuple, Case, Cast, Collate, Function, AggregateFunction, Over, PartitionBy(Item) |
| References | Identifier, SchemableIdentifier, Table, Column, Reference, SimpleReferenceExpression, Alias, List |
| JSON | JSONReference, JSONPath, JSONPathLeg, JSONOperatorChain |
| DDL | CreateTable, AlterTable, DropTable, CreateIndex, DropIndex, Create/DropSchema, Create/DropView, RefreshMaterializedView, Create/Drop/AlterType, AddValue, RenameValue, ColumnDefinition, Add/Drop/Modify/Alter/RenameColumn, DataType, DefaultValue, Generated, References, the constraint nodes, Add/Drop/RenameConstraint, AddIndex |

## Builder surface

- `QueryCreator`: `selectFrom`, `selectNoFrom`, `insertInto`, `replaceInto`, `updateTable`, `deleteFrom`, `mergeInto`, `with`, `withRecursive`, `withSchema`, `withPlugin`.
- `SelectQueryBuilder`: `select`, `selectAll`, `distinct`, `distinctOn`, `where`, `whereRef`, `having`, `groupBy`, `orderBy`, `limit`, `offset`, `fetch`; inner, left, right, full, cross joins and their lateral forms; `union`, `intersect`, `except` (and `All`); `forUpdate`, `forShare`, `skipLocked`, `noWait`; `modifyFront`, `modifyEnd`, `clear*`; `$call`, `$if`, `as`, `explain`, `compile`, `execute`, `executeTakeFirst`, `executeTakeFirstOrThrow`, `stream`.
- Insert: `values`, `columns`, `defaultValues`, `onConflict(oc => oc.column(s).doNothing() | doUpdateSet())`, `orIgnore`/`orReplace`/… (SQLite), `returning`, `returningAll`.
- Update and delete: `set`, `from`, joins, `where`, `returning`, `using`.
- Merge (`merge-query-builder.ts`): `using`, `whenMatched`, `whenNotMatched`, `thenUpdateSet`, `thenDelete`, `thenInsertValues`.
- `fn` (`query-builder/function-module.ts`): `count`, `countAll`, `sum`, `avg`, `min`, `max`, `coalesce`, `agg`, and arbitrary functions; aggregates take `distinct`, `orderBy`, `filterWhere`, `over`.
- JSON: `json-path-builder.ts`; `helpers/postgres.ts` and `helpers/sqlite.ts` provide `jsonArrayFrom`, `jsonObjectFrom`, `jsonBuildObject`.
- Dynamic identifiers: `dynamic/*` (`db.dynamic.ref`, `db.dynamic.table`).

## Type safety in TypeScript

`util/column-type.ts`: `ColumnType<Select, Insert, Update>`, `Generated<T>`, `GeneratedAlways<T>`, `Selectable`, `Insertable`, `Updateable`. Builders carry `<DB, TB, O>`; string-literal parsing adds aliases and output columns at the type level. None of it exists at runtime, and `Kysely<any>` turns it off. Rust has no structural records or literal-type parsing, which is why kiseri starts untyped (`architecture.md`, D3).

## Dialects

- Default compiler (`default-query-compiler.ts:1841-1893`): `"` identifiers, `$N` placeholders, `''` string escaping.
- Postgres: the compiler only overrides `sanitizeIdentifier`. Adapter: transactional DDL and `returning` supported; migration lock is `pg_advisory_lock(3853314791062309107)` with `lock_timeout` of one hour. Driver uses a pool, `pg-cursor` for streams, and a control client for cancel. Introspector reads `pg_catalog` and `pg_get_serial_sequence`.
- SQLite: `?` placeholders, `autoincrement`, `insert or <action>`, `default` compiles to `null`. Adapter: one connection (mutex), `supportsTransactionalDdl = false` (conservative), `returning` supported, lock is a no-op. Introspector reads `sqlite_master` with `pragma_table_info` and finds autoincrement by searching the stored `CREATE` SQL.

## Schema and migrator

- Schema builders in `schema/` (`createTable`, `alterTable`, `createIndex`, views, types); column options in `column-definition-builder.ts`.
- `migration/migrator.ts`: a migration is `{ up(db), down?(db) }` from a `MigrationProvider`. Tables `kysely_migration(name pk, timestamp)` and `kysely_migration_lock(id pk, is_locked)`. API: `getMigrations`, `migrateToLatest`, `migrateTo(name | NO_MIGRATIONS)`, `migrateUp`, `migrateDown`, each returning `MigrationResultSet { error?, results }` instead of throwing. One connection, the adapter lock, a transaction when DDL is transactional. No batches, so kysely-ctl's `rollback` means all.

## Plugins

CamelCase, WithSchema (the migrator needs it), ParseJSONResults, HandleEmptyInLists, DeduplicateJoins, ImmediateValue, SafeNullComparison. Applied in order in `query-executor-base.ts:40`.

## kysely-ctl

`init`, `migrate make|latest|up|down|rollback --all|list`, `seed make|run|list`, `sql`. Config file `kysely.config.ts` (dialect, plugins, `migrations { migrationFolder, migrationTableName, allowUnorderedMigrations, disableTransactions, … }`, `seeds`), with environments through c12. It imports user TypeScript at runtime, which a Rust CLI cannot do.

## Builder cost and immutability

Builders freeze their props and return a new builder per call; `cloneWith*` copies the top node and one list, sharing untouched subtrees (`operation-node/select-query-node.ts:121-128`, `query-builder/select-query-builder.ts:2183-2200`). `where` nests left-deep `AndNode`s (`where-node.ts:36-44`). Plugins rebuild the whole tree on every compile (`operation-node-transformer.ts:285-308`). The compiler is one mutable instance reset per call (`default-query-compiler.ts:137-150`).

Implication: owned `Clone` nodes, builder methods take `self` and return `Self` (clone only to branch), plugins take and return `Node` by value, and each `compile` gets fresh compiler state.

## Executor, connections, transactions

- `ConnectionProvider.provideConnection(consumer)` is a bracket: acquire, run, release in `finally` (`driver/default-connection-provider.ts:12-26`). `RuntimeDriver` adds lazy `init`, the one-connection mutex when the adapter says so, and logging by wrapping each connection (`runtime-driver.ts:59-115,209-258`).
- `db.connection().execute(cb)` pins one connection through `SingleConnectionProvider`, which serialises concurrent queries (`single-connection-provider.ts:17-24`).
- `transaction().execute` pins the connection, begins, runs the callback, commits, and rolls back on error; nested `transaction()` throws (`kysely.ts:734-767,1004-1054`). On SQLite, using the outer `db` inside the callback deadlocks on the mutex (observed); on Postgres it takes a second connection.
- `startTransaction()` returns a `ControlledTransaction` with `commit`, `rollback`, and savepoints whose names pass through identifier quoting (`kysely.ts:1085-1420`, `parser/savepoint-parser.ts:22-31`). States: active, committed, rolled back, aborted. Drivers mark aborted transactions (`driver/errors.ts`; Postgres reads the `COMMIT` tag, `postgres-driver.ts:99-108`).
- `stream(chunkSize = 100)` holds a connection for its life; plugins' `transformResult` runs once per chunk (`query-executor-base.ts:182-290`). Postgres reads a cursor; SQLite yields one row per chunk and streams selects only.
- Cancellation: `AbortSignal` and `inflightQueryAbortStrategy` (`ignore query`, `cancel query`, `kill session`) through optional connection hooks; Postgres uses `pg_cancel_backend`/`pg_terminate_backend` on a control client (`util/abort.ts`, `postgres-driver.ts:199-372`).

## Errors

Four classes: `NoResultError`, `AbortedTransactionError`, `CommittedTransactionError`, and the internal `MigrationResultSetError`. About 77 other throw sites are plain `Error` strings. Driver errors pass through unwrapped: no error codes or constraint names. `executeTakeFirstOrThrow` takes an error constructor or factory (`select-query-builder.ts:2693-2716`).

## SQL-safety surface

- `sql` template values become bound parameters by default; builders embed as subtrees (`raw-builder/sql.ts:466-472`). An array is one parameter.
- `sql.ref`, `sql.table`, `sql.id` quote identifiers; `sanitizeIdentifier` doubles the quote character (`default-query-compiler.ts:497-512,1869-1885`). `sql.lit` inlines with `'` doubled (`:1887-1889`), which assumes Postgres `standard_conforming_strings=on`. `sql.raw` emits any string verbatim.
- Data types, operators, order directions, and modifiers are checked against allow-lists (`parser/data-type-parser.ts:12-23`, `binary-operation-parser.ts:166-178`); `limit`/`offset` are bound.

## Parsers and values

- Operators: a fixed list (`operator-node.ts:135`); anything else throws `invalid operator`.
- `'t as a'` splits on the exact lowercase ` as `; `'a AS b'` becomes one identifier, `'a as b as c'` drops `c` (`table-parser.ts:132-142`). `'a.b.c'` as a table silently drops `c` (`:144-153`); a column reference takes up to three parts (`reference-parser.ts:159-177`). `select('*')` quotes `"*"`; use `selectAll()`.
- Shapes are not validated: `values([])` emits `insert into "t" () values `, `set({})` emits `update "t" set `.
- Values reach `CompiledQuery.parameters` unconverted; the driver converts. Immediates (inlined) only for `is null`, empty-filter constants, `lit`, `defaultTo`. `and([])` is `1 = 1`, `or([])` is `1 = 0`. Empty `in ()` is emitted as is unless `HandleEmptyInListsPlugin` rewrites it.

## Logging and query ids

`log` is a level list or a function receiving `{ level, query, queryDurationMillis, error? }` (`util/log.ts`). `QueryId` is a random string minted per root builder and carried through plugins, compiler, and result (`util/query-id.ts`), used to correlate and to cancel the right query.

## Migrator details

- `migrationTableSchema` adds `WithSchemaPlugin` and creates the schema (`migrator.ts:162-190,366-390`). Bootstrap creates the table, lock table, and lock row, tolerating races (`:317-338,454-480`).
- The lock table is vestigial on Postgres and SQLite: Postgres uses `pg_advisory_lock`, SQLite a no-op (`postgres-adapter.ts:18-39`, `sqlite-adapter.ts:25-38`).
- With transactional DDL the whole run is one transaction; otherwise none (`:505-583`). Results collected per migration; the first failure stops the run and later ones stay `NotExecuted` (`:714-836`). After a rolled-back batch the earlier results still read `Success` (read, not run).
- A migration without `down` is skipped on the way down, its row kept (`:739-754`).

## Kysely 0.30 beta

`v0.30.0-beta.3` (`fb3e3f50`, 2026-12-05, npm `next`, separate branch): migrator `transactionMode: 'per-run' | 'per-migration' | 'none'` with a per-migration `transaction: false`; `migrateTo(name, { direction })`; introspector `where` and `comment`; SQLite streams any row-returning query; `on conflict do select`.

## kysely-ctl config and seeds

- Config `kysely.config.*` found upward from the cwd and loaded by `c12`, with `.env` and `.env.<environment>` (`config/get-config.mts:45-143`). Defaults: `migrations`, `seeds`, millisecond prefix.
- Seeds: `{ seed(db) }`, untracked, no transaction, `readdir` order, stop at the first error; `seed run --specific` (`seeds/seeder.mts`).

## Rust prior art

| Crate | Model | Difference from a Kysely port |
| --- | --- | --- |
| sea-query | Dynamic AST, a backend trait per database | No plugin pipeline, executor, adapter flags, migrator, or `eb` callbacks |
| diesel | Fully typed through `table!` | Shows the ceiling and the cost of a typed-first API |
| sqlx | Drivers, pool, `query!`, string `QueryBuilder`, migrations | Not an AST builder (`research/sqlx.md`) |
