# Kysely: architecture map for the port

updated: 2026-12-11T20:00:00+07:00

Read from Kysely `0.29.9`, commit `5c32a230ee780f3392460da41f6b756d665b27f6` (2026-12-10), and kysely-ctl `0.22.0`, commit `466d8365587793c0a25bf3ac4c1fa4a9b6e3e7cd` (2026-11-24). Paths are relative to `kysely/src/` unless stated. Re-clone with `git clone --depth 1 https://github.com/kysely-org/kysely` and check out the commit before porting a file.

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

## Rust prior art

| Crate | Model | Difference from a Kysely port |
| --- | --- | --- |
| sea-query | Dynamic AST, a backend trait per database | No plugin pipeline, executor, adapter flags, migrator, or `eb` callbacks |
| diesel | Fully typed through `table!` | Shows the ceiling and the cost of a typed-first API |
| sqlx | Drivers, pool, `query!`, string `QueryBuilder`, migrations | Not an AST builder (`research/sqlx.md`) |
