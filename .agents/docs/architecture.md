# Architecture

updated: 2026-12-15T02:45:33+07:00

Decisions with their reasons and rejected alternatives. Kysely's design is the default; a record here explains each place kiseri differs. Research behind them: `research/`.

## Target shape

```text
kiseri (core, no async runtime)
  Kiseri ── Kiseri::new(dialect) holds the compiler and adapter of its dialect, Clone + Send + Sync
     │       derefs to QueryCreator: select_from / insert_into / update_table / delete_from
     ▼
  builders      take `self`, return `Self`; `and_where_expr` and `having_expr` take an ExpressionBuilder
     │            `schema()` starts the create, alter, and drop builders; `introspection()` reads tables
     ▼
  operation_node  one struct per node kind, RootNode and ExpressionNode as enums, owned and `Clone`
     ▼
  plugins       Transformer over the tree by value, then a result transform (Transformer exists, plugins not yet)
     ▼
  QueryCompiler trait + DefaultQueryCompiler (hooks: placeholder, quote_ident, …)
     │            every input error surfaces here: compile() -> Result
     ▼
  CompiledQuery { sql, parameters: Vec<Value>, query, query_id }
     ▼
  QueryExecutor ── Dialect { driver, compiler, adapter, introspector }
                       Driver ── Connection ── QueryResult { rows, rows_affected, last_insert_id }
  Row           per-column `get::<T>(index | name)`, `FromRow`
  Migrator      per-migration transactions, batches, checksums, advisory lock
  dialects      in the driver crates, not here: each has its compiler, adapter, and introspector
                (SQLite `?`, Postgres `$n`)

kiseri-macros    #[derive(FromRow)], migrations!(dir), later #[derive(Table)]
kiseri-sqlite    the SQLite dialect; behind the default `driver` feature, rusqlite on a dedicated std thread
kiseri-postgres  the Postgres dialect; behind `driver`, tokio-postgres + deadpool's core on a `Runtime` (tokio or smol), cancel via control connection (D67)
kiseri-turso     turso, the SQLite dialect from kiseri-sqlite without its driver (deferred)
kiseri-libsql    libsql, remote Turso Cloud (deferred)
kiseri-cli       the `kiseri` binary and `kiseri_cli::run` for Rust migrations
```

This is the plan, partly built: `kiseri` has the builders, nodes, the default compiler, the dialect traits, the executor, rows, transactions, streams, cancellation, and the `tracing` events, and `kiseri-sqlite` and `kiseri-postgres` hold the dialects and run queries (D38 to D49, D65). The schema builders, introspectors, and the migrator are in too (D50 to D58). The CLI parses its commands and resolves its configuration and driver (D59); `init`, `completions`, the `migration:` and `database:` commands run, and Rust migrations run through a runner (D60 to D62); `sql` runs one statement (D63); seeds run from `.sql` files (D64). The plugins and the Turso and libSQL drivers are not written (`shape.md`).

## Differences with Kysely

Every place kiseri's concept, behavior, emitted SQL, API shape, or error handling differs from Kysely, deliberate or forced, has a row here. A row lands in the commit that introduces the difference, and its record carries the reason and the rejected alternatives. A difference that exists only in a plan waits until the plan's phase lands.

| # | Area | Kysely | kiseri | Record |
| --- | --- | --- | --- | --- |
| K1 | Typing | Typed through TypeScript generics over a database interface | Untyped builder first; a typed layer later produces the same nodes | D3 |
| K2 | Parameters | Any JavaScript value | A closed `Value` enum; JSON, UUID, and dates behind features | D4, D43 |
| K3 | Builder state | Frozen objects that share subtrees | Builders take `self` by value; `.clone()` to branch | D13 |
| K4 | Input errors | Thrown at call time or compile time; empty shapes compile (`select from "t"`) | Collected and returned by `compile()`; empty select, insert, and update are errors | D14, D34 |
| K5 | Raw SQL | `sql.raw` and `RawNode.createWithSql` take any string | `&'static str` or `AssertSqlSafe` on every public path; `RawNode` and `Op::custom` sealed | D15, D38 |
| K6 | String references | Extra parts dropped; `"a AS b"` is one identifier; `orderBy('col asc')` accepted | Strict parse; ambiguous input is a `compile()` error; direction is a separate argument | D16, D37 |
| K7 | Empty `in` and null comparison | `in ()` and `= $1` with null emitted as written unless a plugin is installed | The compiler writes `1 = 0`, `1 = 1`, `is null`, `is not null` | D18, D34 |
| K8 | Overloaded arguments | One method takes a string, array, object, expression, or callback | Carrier traits (`IntoOperand`, `IntoReference`, …) and split methods (`and_where`, `and_where_ref`, `and_where_expr`, `set_expr`) | D35, D37, D49 |
| K9 | Literals | `eb.lit` throws on text; `sql.lit` inlines any value | Both take numbers, booleans, and null; text or bytes give `InvalidImmediateValue` | D35 |
| K10 | `sql.join`, `limit`, `offset` | Default comma-and-space separator; limit and offset take a value expression | Separator always given; limit and offset take `impl Into<i64>` and bind it | D35 |
| K11 | Instance without a driver | `DummyDriver` returns empty results | `compile_only()`; running a query is `Error::NoDriver` | D36, D39 |
| K12 | Write results | `execute()` returns rows or a summary depending on `returning` | `execute()` returns rows; `execute_result()` returns the summary | D40 |
| K13 | `QueryResult` | Has `numChangedRows` | Omitted (only MySQL reports it) | D39 |
| K14 | Acquire timeout | None in core | Each driver owns its timeout and returns `ConnectionBusy` | D6, D39, D45 |
| K15 | Rows | Plain objects | `Row` with per-column `get::<T>`, range-checked `FromValue`, `#[derive(FromRow)]` | D23, D42, D44 |
| K16 | Streams | Async iterator, `chunkSize` defaults to 100 | `futures_core::Stream` of rows; `stream(chunk_size)` takes the size | D19, D39 |
| K17 | Errors | Driver errors pass through; no codes or kinds | One `Error` enum and a `DatabaseError` trait with code, constraint, table, kind | D21, D41 |
| K18 | Error text | The driver's message, including Postgres `DETAIL` | `PostgresError` display omits `DETAIL` and `HINT`; `db_error()` returns them | D46 |
| K19 | Logging | A `log` callback | `tracing` events behind a feature; parameters only on request; no error message | D22 |
| K20 | Transaction callback | A clonable `trx`; the outer `db` inside a SQLite callback hangs | `&mut Transaction`; waiting for the connection times out with `ConnectionBusy` | D6 |
| K21 | Transaction commands | On `Driver` | On `DatabaseConnection` | D47 |
| K22 | Savepoint SQL | Built by the driver's savepoint hooks | Compiled in core with the name quoted as an identifier | D47 |
| K23 | Aborted Postgres commit | Read from the `COMMIT` command tag | `select 1; commit` in one message; a 25P02 is `TransactionAborted` | D47 |
| K24 | Postgres stream in a transaction | `pg-cursor` | Rows read as the server sends them, without a portal, so the caller's transaction is not nested | D47 |
| K25 | Postgres affected rows | From the command tag | From the root node kind; raw SQL counts only when it returns no columns | D46 |
| K26 | Migration sources | TypeScript objects with `up` and `down` | One SQL file per migration with `-- +kiseri-up` and `-- +kiseri-down` markers, or Rust code embedded by `migrations!` | D8 |
| K27 | Migration names | Sorted by name; kysely-ctl uses a millisecond prefix | Six-digit sequential or UTC timestamp version, sorted numerically; duplicates are errors | D11 |
| K28 | Migration tables | `kysely_migration (name, timestamp)` and an unused lock table | `kiseri_migration` with version, batch, checksum, duration; no lock table | D24 |
| K29 | Rollback | No batches; `migrateDown` one at a time | The last batch, the last N, or back to a named migration | D25 |
| K30 | Migration transactions | The whole run in one transaction (0.29) | One transaction per migration, recorded inside it; opt-out per migration | D26 |
| K31 | Unordered and missing migrations | Errors unless allowed | Same, plus SHA-256 checksums of applied files | D27, D28 |
| K32 | Seeds | kysely-ctl: directory order, no transaction | Name order, each in its own transaction | D29, D64 |
| K33 | CLI and config | kysely-ctl nested commands; `kysely.config.ts` | `<group>:<verb>` commands; `kiseri.toml` plus the environment, one per app | D12, D30, D32, D59 |
| K34 | Schema builder scope | Builders for MySQL and MSSQL options, views, schemas, types, materialized views | Only what SQLite or Postgres can run; views, schemas, types, and materialized views wait for roadmap Phase 4 | D50 |
| K35 | Text defaults on Postgres | `'…'` with `'` doubled, wrong when `standard_conforming_strings` is off | `E'…'` with `\` and `'` doubled; SQLite keeps `'` doubling | D52 |
| K36 | Invalid column definitions | Plain thrown errors (`on_delete` without `references`, `stored` without a generated expression) | `Error::InvalidColumnDefinition` from `compile()` | D51 |
| K37 | DDL option words | Strings for foreign key actions, `on commit`, and `cascade`/`restrict` | Enums: `OnModifyForeignAction`, `OnCommitAction`, `DropConstraintModifier` | D50 |
| K38 | Column and constraint callbacks | Optional callback argument (`addColumn(name, type, build?)`) | Two methods: `add_column` and `add_column_with`, likewise `drop_column_with`; expressions through `column_expr` and `as_expr` | D50 |
| K39 | `renameConstraint` result | Returns the drop-constraint builder, whose `ifExists` fails | Returns `AlterTableExecutor` | D50 |
| K40 | Postgres introspector query | `has_schema_privilege` by schema name; serial columns through `pg_get_serial_sequence` | By schema oid; auto-increment through `pg_depend`, so a schema dropped by another session mid-query does not fail the call | D53 |
| K41 | SQLite introspector filter | `not like 'sqlite_%'` hides any table starting with `sqlite` plus one character | The underscore is escaped, so only `sqlite_` tables are hidden | D53 |
| K42 | Migrator results | `MigrationResultSet { error, results }`, never throws; failed shows `Error`, the rest `NotExecuted` | `Result<Vec<MigrationResult>>`; `MigrationError::Failed` holds the results that finished | D58 |
| K43 | Migration without `down` | Skipped on the way down, row kept | Validation fails with `MigrationError::Irreversible` before anything runs | D58 |
| K44 | Applied-migration order | By timestamp and name, with clock-skew handling | By batch, then version; no clock enters the order | D57 |
| K45 | Migration lock and bootstrap | Creates the tables, then takes the lock; a vestigial lock table | Takes the lock first, one table; a dropped run kills its session so the lock never returns to the pool | D54, D57 |
| K46 | SQLite transactional DDL | `supportsTransactionalDdl` is `false` | `true`; a test proves DDL rolls back | D54 |
| K47 | Migrator connection | Can run inside a caller's transaction | Takes `&Kiseri` and pins its own connection | D57 |
| K48 | Down operations | `migrateTo(NO_MIGRATIONS)`; `migrateDown` one step | `reset()`; `migrate_down(n)`; `rollback_batch()` | D57 |
| K49 | Migration hooks | None | `on_migrating`, `on_migrated`, `on_failed` | D33, D57 |
| K50 | `executed_at` | An ISO string from the client clock | The database's `current_timestamp` | D57 |
| K51 | Migration loading | Modules imported at run time; files without a migration export are skipped | `migrations!` embeds the folder at compile time and a bad name or missing `up` is a compile error; `read_sql_dir` reads `.sql` and fails on `.rs` | D55, D56 |
| K52 | Waiting for the Postgres migration lock | One blocking `pg_advisory_lock` under a one-hour `lock_timeout`; the waiter's open snapshot deadlocks a holder running `create index concurrently` (`40P01`) | `pg_try_advisory_lock` in a loop with `pg_sleep(0.1)` between attempts, an hour at most (`std::time::Instant`); the timeout is `MigrationError::LockTimeout { waited }`, where Kysely's is the driver error of `lock_timeout`; the statements select a boolean, since `void` has no `Value` | D54 |
| K53 | Listing migrations | `getMigrations()` returns each migration with its `executedAt` | `status()` returns a state (applied, pending, changed, missing), the batch, and the time, and reads without creating the table or taking the lock | D58 |
| K54 | Finding the migration table for `status()` | `#doesTableExist` matches a table of the name in any schema when the name has none, then reads it unqualified | Looks in the schema `ensure_table` creates it in (the current schema); a same-named table elsewhere is ignored | D57 |
| K55 | CLI configuration sources | kysely-ctl loads `kysely.config.ts` through c12, which also reads `.env.<environment>` files and merges layers | One `kiseri.toml` (nearest, walking up), one `.env` beside it, read by kiseri's own parser; the URL is the first of `--database-url`, the config, the process environment, the `.env`; an unknown key is an error; no `.env.<environment>` | D59 |
| K56 | Drivers in the CLI | kysely-ctl runs the dialect the TypeScript config constructs | The URL scheme picks the driver; each driver is a Cargo feature of `kiseri-cli` (`postgres`, `sqlite`, both default), and a URL whose driver is compiled out fails naming the feature | D59 |
| K57 | CLI migration commands | kysely-ctl: `migrate make`, `latest`, `up`, `down`, `rollback --all`, `list` | `migration:create`, `run`, `rollback` (the last batch; `--step N`; `--to <name>`), `reset` (everything, guarded), `status`, `fix`; `--ignore-checksum` on `run`, `rollback`, and `reset`; no one-step `up` command | D12, D25, D60 |
| K58 | Migration list | `migrate list` | `migration:status` prints a table of name, state (applied, pending, changed, missing), batch, and the database's time | D58, D60 |
| K59 | New migration file | `migrate make` writes a TypeScript template under a millisecond prefix | A SQL (or `--rust`) template picked from the name: create-table, alter-table, or empty; a snake-case name is required; an existing file is never overwritten | D11, D60 |
| K60 | Renumbering timestamp files | None | `migration:fix` renames timestamp-versioned files into the sequence and warns for a renamed file the table already records | D11, D60 |
| K61 | Guard on destructive commands | None | `migration:reset`, `migration:fresh`, `database:drop`, and `database:reset` ask for the database name unless it is local or `--force` is given; a non-terminal stdin without `--force` fails before connecting | D31, D60 |
| K62 | Running Rust migrations from the CLI | kysely-ctl imports the migration modules at run time | The `kiseri` binary cannot load Rust: a folder with a `.rs` file sends every command that runs migrations to `[migrations] runner`, a user binary that calls `kiseri_cli::run`; without `runner` the command fails naming the key | D8, D61 |
| K63 | Database lifecycle | kysely-ctl has no `database` commands | `database:create`, `drop`, and `reset`: Postgres through the `postgres` maintenance database with the name quoted as an identifier, SQLite as a file with its `-wal`, `-shm`, and `-journal`; `sqlite::memory:` and the maintenance database are refused | D12, D62 |
| K64 | Fresh start | kysely-ctl has no equivalent | `migration:fresh` drops every table and view of the current schema (Postgres `cascade`, SQLite with `foreign_keys` off), then runs every migration; types, sequences, functions, other schemas, and materialized views that depend on no dropped table stay | D12, D62 |
| K65 | One-off queries | kysely-ctl has no command that runs SQL | `kiseri sql "<query>"` runs one statement and prints an aligned text table (header, rule, rows, `(N rows)`), or with `--json` one array of row objects in column order; a statement without rows prints `N rows affected` | D12, D63 |
| K66 | Splitting a SQL script into statements | None: a migration is a function, and kysely-ctl seeds are TypeScript modules | `kiseri::migration::split_statements(text)` splits a script with the migration parser, so `-- +kiseri-statement-begin` and `-- +kiseri-statement-end` keep a function body whole; the `-up`, `-down`, and `-no-transaction` markers are errors in a script | D64 |
| K67 | Seeds | kysely-ctl runs the exported `seed` function of each TypeScript file in `readdir` order, with no transaction | Each seed is a `.sql` file, run in file name order, each in its own transaction, stopping at the first error with that seed rolled back; an `.rs` file is an error; `seed:create` writes a SQL file with no version prefix; every seed is read and split before the first one runs | D29, D64 |
| K68 | Where a dialect lives | `kysely` ships every dialect (compiler, adapter, introspector) beside the core; the driver is whatever the user passes in | Each dialect is in its driver crate (`kiseri-sqlite`, `kiseri-postgres`), and the core holds only the traits and the default compiler; the driver is behind a default `driver` feature, so `default-features = false` gives the dialect alone | D65 |
| K69 | Counts in a streamed chunk | `streamQuery` yields `{ rows }` only | A chunk is a `QueryResult`; a statement that returns no rows streams one chunk with `num_affected_rows` on every driver (SQLite from `changes`, Postgres from the command tag's count), and a statement that returns rows streams chunks without counts; `Kiseri::stream` and `stream_as` drop the counts, so only a caller of the driver trait sees it (`issue-00005`) | D47 |
| K70 | A unary minus over a negative operand | `visitUnaryOperation` writes the operator and the operand with no space, so `-` over the immediate `-1` is `--1`, a line comment | The compiler writes a space after `-` when the operand's text starts with `-` (`- -1`); any other operand stays unspaced (`-"id"`, `-$1`) | issue-00001, plan-00007 P1 |
| K71 | The introspector hides a renamed migration table | `getTables` hides only the default migration table names (`kysely_migration`, `kysely_migration_lock`); a table named with `migrationTableName` is listed | `DatabaseMetadataOptions::migration_table: Option<String>` names the table to hide, as `table` or `schema.table`: `None` hides `kiseri_migration`, `Some` hides that name instead (so a table called `kiseri_migration` shows), and `with_internal_tables` lists everything. On Postgres a bare name hides in every schema and a qualified one only in its schema; on SQLite (no schemas) `main.name` hides `name`, and another schema hides nothing, since only `main` is read. A name with an empty part or more than two parts fails with `Error::InvalidReference`, unless `with_internal_tables` is set, which reads no name. The name is bound, never put in the statement | issue-00004, plan-00007 P5 |
| K72 | Filter method name | `where(lhs, op, rhs)` and `where(cb)`; a second call joins with `and` | `and_where(lhs, op, rhs)`, `and_where_ref(lhs, op, rhs_ref)`, and `and_where_expr(\|eb\| …)` on the select, update, and delete builders; `CreateIndexBuilder` has `and_where` and `and_where_expr`. `where` is a Rust keyword, and the name says what a second call does; there is no `or_where` (write `and_where_expr(\|eb\| eb.or(…))`) and no alias. `having`, `having_ref`, and `having_expr` keep Kysely's name. The emitted SQL is the same | D37, plan-00009 P1 |
| K73 | Configuring the Postgres driver | `PostgresDialectConfig` takes a `pool` (a `pg.Pool` or a factory), a `cursor` class, and the hooks `onCreateConnection` and `onReserveConnection`; JavaScript has one event loop, so there is no runtime to choose, and the TLS settings live in the pool's own config | `PostgresDriver::builder(url)` takes `max_size`, `wait_timeout`, `connect_timeout`, `tls(connector)` (feature `tls`, any `MakeTlsConnect<Socket>`), and `runtime(impl Runtime)`, and `build()` returns the driver; `PostgresDriver::connect(url)` is the shortcut (tokio, no TLS, 5 s timeouts, feature `runtime-tokio`). The `Runtime` trait (spawn, sleep, sockets) has no Kysely counterpart; a build with no runtime feature must call `.runtime(...)`, and a missing one is `Error::Driver`. There is no way to pass a pool in (the pool type is private), no `cursor` (streaming reads a portal, D46), and no create or reserve hook; `wait_timeout` and `connect_timeout` are a bounded `Duration` that always has a value (5 s by default) where `pg.Pool` waits for ever by default; an unbounded wait is rejected on purpose, so a stuck pool fails its callers instead of hanging them. The connector is asked for a TLS session with the `host` of the settings even when `hostaddr` gives the address, and secures the cancel request too. `statement_cache_size(usize)` sets a bounded cache of prepared statements per connection (100 by default, `0` is off): `pg` sends each statement unnamed and keeps no cache, so every query is one round trip there, and a cache is how kiseri gets back to it. `health_check_after(Option<Duration>)` (30 s by default, `None` is off) sends an empty query to a connection that sat idle before handing it out, which Kysely's `pg` pool does not do, and `Runtime::connect_tcp` takes a `TcpOptions` so the connection string's keepalive settings reach the socket | D2, D67, D68 |
| K74 | Aliased expressions in the select list | `expr.as(alias)` and `qb.as(alias)` return an `AliasedExpression`; `select` takes strings, aliased expressions, and `(eb) => aliased` in one array or call; an empty alias is written as `""` | `Expression::as_` and `SelectQueryBuilder::as_` return `AliasedExpression` (`as` is a Rust keyword, so `as_` as for `ref_`); `select(names)` stays strings only and `select_expr(\|eb\| [..])` takes the aliased items from an iterator (array, `Vec`), so a mix is two calls, and the selections keep the order of the calls. The alias is always an `IdentifierNode`, so it is quoted and never raw text; an empty alias is `Error::InvalidAlias` from `compile()`. A single aliased item is `[item]`, not a bare value | S1, S2, plan-00012 P1 |
| K75 | A subquery as a table | `selectFrom`, `innerJoin`, `leftJoin`, `rightJoin`, `fullJoin`, and `crossJoin` take a table name, an aliased expression, a list of them, or a callback | The same methods and `ExpressionBuilder::select_from` take `impl IntoTable`: `&str`, `String`, or an `AliasedExpression` (a subquery from `db.select_from(..).as_(..)` or `eb.select_from(..).as_(..)`, or raw SQL with `as_`). A subquery with no alias does not compile; there is no list of tables and no callback form (the closure is a `db` call or `eb`). A string table keeps kiseri's own parser (`schema.table as alias`, K8) | S2, plan-00012 P1 |
| K76 | `selectNoFrom` | `db.selectNoFrom(selections)` takes an array, a callback, or one item | `QueryCreator::select_no_from(\|eb\| [..])` takes one closure that returns aliased expressions, as `select_expr` does; it keeps no `_expr` suffix because the string form has nothing to select | S1, plan-00012 P1 |
| K77 | `parens`, `between`, `betweenSymmetric`, `cast` | `parens(lhs, op, rhs)` or `parens(expr)`; `between(expr, start, end)` and `betweenSymmetric` build a binary operation with the operator `between`; `cast(expr, dataType)` builds a `CastNode` with the data type from `parseDataTypeExpression` | `eb.parens(expression)` only (the three-argument form is `eb.parens(eb.cmp(lhs, op, rhs))`), and a parenthesised expression is returned as it is, as Kysely does; `eb.between` and `eb.between_symmetric` take `IntoReference`, `IntoOperand`, `IntoOperand` and add `Op::Between` and `Op::BetweenSymmetric`, which `"between"` text still does not parse to, as before; `eb.cast(expr, data_type)` takes `IntoDataType`, the same strict list as the schema builders (D51), so a type outside the list is `Error::InvalidDataType` unless it is an expression such as `sql::raw("int4range")`. `between symmetric` fails `compile()` on SQLite with `Error::UnsupportedClause`, whose database has no such operator (K81); Kysely writes it for every dialect and tests it on Postgres only | D51, plan-00012 P1, P2 |
| K78 | The join callback | `innerJoin(table, (join) => join.on(..).onRef(..).onTrue())` is an overload of the three-argument method; `JoinBuilder.on` takes `(lhs, op, rhs)` or an expression; a callback that adds no condition emits `inner join "pet"` with no `on` | `inner_join_on`, `left_join_on`, `right_join_on`, and `full_join_on` take `(table: impl IntoTable, \|join\| ..)`, and the short `inner_join(table, lhs, rhs)` keeps its name (Rust has no overloads). `JoinBuilder` has `on(lhs, op, rhs)`, `on_ref(lhs, op, rhs)`, `on_expr(\|eb\| ..)` (Kysely's `on(expression)`), and `on_true()`; each call joins the earlier ones with `and`, and there is no `$call`. A callback that adds no condition makes `compile()` return `Error::InvalidJoin`, because the SQL Kysely writes is invalid on Postgres and has no meaning on the others. The same builder serves the select, update, and delete builders | S1, Q1, plan-00012 P2 |
| K79 | Lateral joins | `innerJoinLateral`, `leftJoinLateral` take `(table, k1, k2)` or `(table, callback)`; `crossJoinLateral(table)`; every dialect emits them, and the tests skip SQLite | `inner_join_lateral(table, \|join\| ..)`, `left_join_lateral(table, \|join\| ..)`, and `cross_join_lateral(table)` on the select builder; the callback form only, since a lateral join has no equality to give (`\|join\| join.on_true()` is the usual body). SQLite has no `lateral`, so its compiler refuses all three (K81) | Q1, Q4, plan-00012 P2 |
| K80 | `update ... from` and `delete ... using` | `from(table \| tables[])` on the update builder and `using(table \| tables[])` on the delete builder, with the join methods after them; a join with no `from` or `using` throws from the compiler, with a message about MySQL; SQLite gets `delete ... using` as written | `UpdateQueryBuilder::from(impl IntoTable)` and `DeleteQueryBuilder::using(impl IntoTable)` take one table per call and add it, so a list is repeated calls (K75). Both builders have the `inner`, `left`, `right`, and `full` joins in the short and `_on` forms. A join with no `from` or `using` is `Error::InvalidJoin` from `compile()`, naming the missing clause; there is no MySQL form (`update ... join ... set`, `delete t1, t2 using ...`). SQLite has no `using` in a `delete`, so its compiler refuses it (K81). New nodes: `UsingNode`, and the `from`, `using`, and `joins` fields of `UpdateQueryNode` and `DeleteQueryNode` | S3, Q4, plan-00012 P2 |
| K81 | A clause the database cannot run | Every dialect's compiler writes the clause; the tests skip the dialect that fails (`NOT_SUPPORTED`), and the database rejects the statement at run time | `DefaultQueryCompiler::check_clause(&self, Clause) -> Result<()>` accepts every clause by default; a dialect matches the `Clause`s its database refuses and returns `clause.unsupported_by("SQLite")`, which is `Error::UnsupportedClause { clause, dialect }` from `compile()`, before any SQL reaches the database. `Clause` is `#[non_exhaustive]` (a dialect keeps a `_` arm) and later phases add variants. The `Error` also gains `InvalidJoin { message }`. SQLite refuses `LateralJoin`, `BetweenSymmetric`, and `DeleteUsing` | S3, S4, Q4, plan-00012 P2 |
| K82 | Function entry points | `eb.fn(name, args)` and `db.fn(name, args)` build a function call; `fn.agg(name, args)`, `count`, `sum`, `avg`, `min`, `max`, `countAll(table?)`, `coalesce`, `any`, `jsonAgg`, and `toJson` hang off the same function; `args` is an array of references | `eb.fn_()` and `db.fn_()` (`QueryCreator::fn_`, for a sort key outside an expression closure) return a `FunctionModule`, because `fn` is a keyword (S1); Kysely's `fn(name, args)` is `call(name, args)`. `agg`, `count`, `sum`, `avg`, `min`, `max`, `coalesce`, and `count_all` follow; `countAll(table)` is `count_all_from(table)`, as `select_all_from` splits `selectAll(table)`. Arguments are `impl IntoArguments`: an array or `Vec` of one kind of reference, a tuple of up to six mixed kinds, or `()`, so `coalesce(("first_name", eb.val("")))` needs no `eb.ref_`. `any`, `jsonAgg`, and `toJson` are not ported (the JSON helpers are phase 6; `any` waits for array operands) | S1, Q2, plan-00012 P3 |
| K83 | A function name | `FunctionNode.create(name, args)` and `AggregateFunctionNode.create(name)` take any string, and the compiler writes it with `append` | The compiler writes the name as it is, unquoted, but only after checking it against `[A-Za-z_][A-Za-z0-9_]*` with at most one `schema.` before it; any other name is `Error::InvalidFunctionName` from `compile()`. The check is in the compiler, so a hand-built `FunctionNode` is checked too. A name that needs quoting (`"MyFunc"`, a name with a space) goes through `sql::raw` | Q2, plan-00012 P3 |
| K84 | The aggregate builder | `AggregateFunctionBuilder` is an `Expression` with `distinct`, `orderBy`, `clearOrderBy`, `withinGroupOrderBy`, `filterWhere` (either form), `filterWhereRef`, `over(cb?)`, `as`, `$call`, `$castTo`, and `$notNull`; `over()` with no callback is the empty window; `partitionBy` takes references or expressions | `AggregateFunctionBuilder` has `distinct`, `order_by`, `within_group_order_by`, `filter_where`, `filter_where_ref`, `filter_where_expr(\|eb\| ..)` (Kysely's `filterWhere(expression)`), `over(\|over\| ..)`, and `as_`; it stands where a reference, an operand, or an `Expression` does (`IntoReference`, `IntoOperand`, and `From` for `Expression`). The empty window is `over(\|over\| over)`. `OverBuilder::partition_by` takes names, like `group_by`, and no `clear_order_by`, `$call`, `$castTo`, or `$notNull` exist. New nodes: `FunctionNode`, `AggregateFunctionNode`, `OverNode`, `PartitionByNode`, `PartitionByItemNode` | S1, Q2, plan-00012 P3 |
| K85 | `case` | `eb.case()` and `eb.case(value)`; `when(lhs, op, rhs)`, `when(expression)`, `when(value)`, `whenRef`, `then(valueOrExpression)`, `thenRef`, `else(valueOrExpression)`, `elseRef`, `end`, `endCase`; the builder states are typed, and a case with no `when` cannot be built | `eb.case()` and `eb.case_value(value)` (Rust has no overloads) return a `CaseBuilder<SearchedCase>` and `CaseBuilder<SimpleCase>`, so `when(lhs, op, rhs)`, `when_ref`, and `when_expr(\|eb\| ..)` exist after `case()` and `when(value)` after `case_value`, and a `then` always follows a `when` (`CaseThenBuilder`, `CaseWhenBuilder`, `CaseEndBuilder`). `else` is `else_` (S1). `then(value)` and `else_(value)` take `impl Into<Value>`: numbers, booleans, and null are written into the SQL, text and the rest are bound, as Kysely does for a JavaScript value; an `Expression` or a subquery goes through `then_expr` and `else_expr` (`impl IntoOperand`, so a number there is a parameter, as `eb.val` makes one). A case node with no `when`, or a `when` with no `then`, is `Error::InvalidCase` from `compile()`. New nodes: `CaseNode` and `WhenNode` | S1, S3, plan-00012 P3 |
| K86 | Function clauses a database cannot run | Both compilers write `within group (order by ..)` and `count("t".*)`; the tests skip SQLite for both | `Clause::WithinGroup` and `Clause::TableWildcardArgument` (a `Reference` of `table.*` as a function argument) are refused by the SQLite compiler with `Error::UnsupportedClause` from `compile()` (K81). `filter(where ..)`, `over(..)`, and `order by` inside the parentheses run on both databases and are written for both | S3, S4, Q4, plan-00012 P3 |
| K87 | Set operations | `union(expr \| exprs[] \| (eb) => ..)`, `unionAll`, `intersect`, `intersectAll`, `except`, `exceptAll`; every dialect writes them, and the tests skip SQLite for `intersect all`, `except all`, and a parenthesized operand (`NOT_SUPPORTED`) | The six methods on the select builder take `impl IntoSetOperands` (a new public trait): a `SelectQueryBuilder`, an `Expression` such as `eb.parens(..)`, an array or `Vec` of them (one set operation each), or a closure over the `ExpressionBuilder` that returns any of them; a closure's parameter needs its type (`\|eb: &ExpressionBuilder\|`), because inference does not pass through the trait. `From<SelectQueryBuilder> for Expression` makes a query an expression, and `eb.parens` takes `impl Into<Expression>`. SQLite has no `intersect all`, `except all`, or `(select ..)` as an operand (checked with `sqlite3` 3.54: a syntax error each), so its compiler refuses `Clause::IntersectAll`, `Clause::ExceptAll`, and `Clause::ParenthesizedSetOperand` with `Error::UnsupportedClause` from `compile()` (K81). New nodes: `SetOperationNode` and `SetOperator`; `SelectQueryNode` gains `set_operations`, written after `having` and before `order by` as Kysely does | S3, Q4, plan-00012 P4 |
| K88 | Common table expressions | `db.with(name \| (cte) => cte(name).materialized(), expr \| (db) => expr)` and `withRecursive`; the expression is a select, insert, update, or delete; `recursive` is set only when the `WithNode` is created, so `with(..).withRecursive(..)` writes no `recursive`; the name is split at the parentheses and the pieces are not checked | `QueryCreator::with(name, SelectQueryBuilder)`, `with_recursive`, `with_materialized`, and `with_not_materialized` return a `QueryCreator` that carries the `WithNode` and the first error, and `select_from`, `select_no_from`, `insert_into`, `update_table`, and `delete_from` start with it (`SelectQueryNode`, `InsertQueryNode`, `UpdateQueryNode`, and `DeleteQueryNode` gain `with`). The materialized forms replace the name callback (Q3). Any `with_recursive` makes the whole clause `with recursive`, the earlier and later expressions included (Q3). The query is a select builder: an insert, update, or delete as the body is not built (the `with.test.ts` case waits). The name is a table name with an optional `(column, column)` list; an empty name or column, an unclosed or nested parenthesis, or text after `)` is `Error::InvalidReference` from `compile()`, a dot is part of the name (a CTE has no schema), and the clause's error comes before the query's own. Both dialects write `materialized` (SQLite reads it from 3.35; the bundled 3.54 runs it in the conformance suite), so there is no clause refusal. New nodes: `WithNode`, `CommonTableExpressionNode`, `CommonTableExpressionNameNode` | S3, Q3, plan-00012 P4 |
| K89 | Insert from a select | `insertInto(t).columns([..]).expression(expr \| (eb) => expr)` sets `values` to any expression; `values` and `expression` share one slot | `InsertQueryBuilder::expression(impl Into<Expression>)` sets the new `InsertQueryNode.expression` and clears `values`, and `values` clears it, so the last call wins as in Kysely. The query is written with no parentheses (`insert into "t" (..) select ..`), and an insert with no rows, no query, and no `default values` is still `Error::EmptyInsert`. There is no closure form: the subquery comes from `db.select_from(..)` or `eb.select_from(..)` | S1, plan-00012 P4 |
| K90 | `on conflict` | `onConflict((oc) => oc.column(..) \| columns([..]) \| constraint(..) \| expression(..))` returns a builder of typed states (`OnConflictBuilder`, then a `OnConflictDoNothingBuilder` or `OnConflictUpdateBuilder`); `doUpdateSet(updates)` takes the assignments; more than one target kind is written as the first one given; an `on conflict` with no action, or `do update` with no assignment, is emitted as it stands | `InsertQueryBuilder::on_conflict(\|oc\| ..)` takes a closure over one public `OnConflictBuilder` (`kiseri::query_builder`): `column`, `columns`, `constraint`, and `expression` pick the target, `do_nothing()` the action, and `do_update_set()` marks `do update set` with the assignments given by `set(column, value)` and `set_expr(column, \|eb\| ..)` (either of the two marks the update itself). `and_where`, `and_where_ref`, and `and_where_expr` filter the target's index before an action and the update after it, as `where` does in Kysely. One builder instead of typed states, because the plan wants every wrong shape reported by `compile()`: `Error::InvalidOnConflict { message }` (a new public variant, S3) for two target kinds, no action, both actions, and `do update` with no assignment. `excluded.col` is `eb.ref_("excluded.col")`. A constraint target is `on conflict on constraint "x"`, which SQLite does not parse (checked with `sqlite3` 3.54), so its compiler refuses `Clause::OnConstraint` with `Error::UnsupportedClause` from `compile()` (K81); the index `where`, the update `where`, `do nothing`, and an expression target run on both databases. SQLite reads `insert .. select .. from .. on conflict` as a join and needs `where true` after the query, as in Kysely. New nodes: `OnConflictNode`; `InsertQueryNode` gains `on_conflict` | S3, Q4, plan-00012 P5 |
| K91 | SQLite insert actions and `replace into` | `insertInto(t).orAbort() \| orFail() \| orIgnore() \| orReplace() \| orRollback()` and `replaceInto(t)` write the keywords for any dialect; the Postgres compiler writes them too | The five `or_*` methods on `InsertQueryBuilder` and `QueryCreator::replace_into(table)` set `InsertQueryNode.or_action` (`OrActionNode`, `OrAction`) and `replace`; the last `or_*` call wins. The Postgres compiler overrides `check_clause` and refuses `Clause::InsertOrAction` and `Clause::ReplaceInto` with `Error::UnsupportedClause` from `compile()` (K81), so Postgres never receives SQL it cannot parse; SQLite and Turso write them. `replace into` and `insert or replace` run on SQLite 3.54 | S3, Q4, plan-00012 P5 |
| K92 | `distinct on` and row locks | `distinctOn(exprs)`, `forUpdate(of?)`, `forShare(of?)`, `forNoKeyUpdate(of?)`, `forKeyShare(of?)`, `skipLocked()`, `noWait()`; the default compiler writes them for every dialect, and SQLite's parser rejects them when it runs the statement | `SelectQueryBuilder::distinct_on(impl IntoArguments)` (an empty list adds nothing) and `for_update`, `for_share`, `for_no_key_update`, `for_key_share`, `skip_locked`, `no_wait` (`SelectModifier` gains six variants, kept in `SelectQueryNode.end_modifiers`, written after `offset`: the lock strengths first, then `nowait` or `skip locked`, whatever the call order). The `of table` list is not built: a lock covers the tables of the query. The SQLite compiler refuses `Clause::DistinctOn` and `Clause::RowLock` with `Error::UnsupportedClause` from `compile()` (K81); Postgres writes them, and the Postgres tests run each against a real server | S3, Q4, plan-00012 P5 |
| K93 | JSON paths | `eb.ref(column, '->' \| '->>' \| '->$' \| '->>$')` returns a builder with `.key(k)` and `.at(i \| 'last' \| '#-N')`; the builder is an expression for select, where, and order by; the default compiler escapes a path member as `'` doubled and `"` backslashed, SQLite's also escapes `\`; a text step is written as `'..'`; a standalone `eb.jsonPath()` for `json_set` | `eb.ref_json(column, JsonOp)` with `JsonOp::{Arrow, ArrowText, ArrowPath, ArrowTextPath}` for `->`, `->>`, `->$`, `->>$` (a new method, because `eb.ref_` takes one argument), returning `JsonPathBuilder` (`kiseri::query_builder`) with `key(&str)`, `at(i64)`, `at_from_end(u32)` (Kysely's `.at('#-N')`; the `last` form is MySQL only and not built), `as_`, and the `IntoReference`, `IntoOperand`, and `From<_> for Expression` impls. New nodes: `JsonReferenceNode` with `JsonTraversal`, `JsonPathNode`, `JsonPathLegNode` with `JsonPathLegKind`, and `JsonOperatorChainNode`, plus `ExpressionNode::JsonReference` and the visitor and transformer methods. The `$` forms are SQLite (and MySQL) syntax that Postgres cannot read, so the Postgres compiler refuses `Clause::JsonPath` with `Error::UnsupportedClause` from `compile()` (K81). Every compiler escapes `\` in a path member (`DefaultQueryCompiler::sanitize_json_path_member`), where Kysely's default does not: a member that ends in `\` would turn the closing quote of the SQL literal into an escaped one in a database that reads `\` in strings. A text step of an operator chain goes through `append_string_literal`, so Postgres writes `->E'url'` where Kysely writes `->'url'`. A member is always a string literal, never raw text, and a column is parsed as a reference (a malformed one is `Error::InvalidReference`). No standalone path (`eb.jsonPath()`), no `last`, and no closure form of `order_by`, so a traversal is ordered through its alias | S3, S4, Q4, plan-00012 P6 |
| K94 | JSON helpers | `jsonArrayFrom`, `jsonObjectFrom`, `jsonBuildObject` in `kysely/helpers/postgres` and `kysely/helpers/sqlite`, taking a select and returning a raw builder; the key of `jsonBuildObject` is written as a literal (`sql.lit`); the SQLite versions throw while the query is built when a selection is not a plain name | `kiseri_postgres::helpers::{json_array_from, json_object_from, json_build_object}` and `kiseri_sqlite::helpers::{..}` (a module of each dialect crate, built without the `driver` feature). They take `impl Into<Expression>` and return an `Expression`; the key list is read through `Expression::to_operation_node` (a new public method that mirrors Kysely's `toOperationNode`, no K-row of its own). The SQLite `json_array_from` and `json_object_from` return `Result<Expression>` and fail with `Error::InvalidReference` on `select_all`, `table.*`, or a selection that has no name, because an `Expression` has no way to carry an error out of a dialect crate. A key is bound as a parameter, because `sql::lit` takes no text: SQLite writes `json_object(?, ..)` and Postgres `json_build_object(cast($1 as text), ..)` (the cast gives the server a type). Postgres `json_array_from` and `json_object_from` take any query, `select_all` included. The SQLite result is JSON text and needs parsing (a `ParseJsonResults` plugin is a later phase) | S3, plan-00012 P6 |

## Decisions

### D1. Seven crates (owner, 2026-12-11)

`kiseri`, `kiseri-macros`, `kiseri-sqlite`, `kiseri-postgres`, `kiseri-turso`, `kiseri-libsql`, `kiseri-cli`. Folders match package names under `crates/`. The binary is `kiseri`; `cargo install kiseri-cli` installs it under that name. `kiseri-macros` exists because a proc-macro must live in its own crate; `kiseri` re-exports it behind a `macros` feature (renamed from `derive` when `migrations!` joined the derive, D56), as serde and sqlx do. `kiseri-libsql` is the remote Turso Cloud driver, kept apart from `kiseri-turso` so each crate wraps one library.

Rejected: a `kiseri-core` plus facade crate (nothing to re-export yet); remote Turso as a `libsql` feature of `kiseri-turso` (two libraries, and possibly two bundled SQLite builds, behind one crate).

### D2. Drivers and runtime (owner, 2026-12-11; the Postgres and runtime clauses superseded by D67)

- **Postgres:** `tokio-postgres` with `default-features = false` plus the features used. *Superseded by D67: pooled by `deadpool`'s core with kiseri's own manager, on a `Runtime` of the user's choice; it no longer requires tokio.* kiseri binds `Value` through its own `ToSql` that matches the server's parameter type, because `i64` binds only to `INT8` (`research/rust-drivers.md`).
- **SQLite:** `rusqlite`, synchronous, owned by a dedicated `std::thread` that takes commands over a channel and streams rows through a bounded channel; runtime-neutral. `Value` converts to `rusqlite::types::Value` and binds with `params_from_iter` (rusqlite 0.44 changed `ToSql`).
- **Turso:** `turso` pinned `=0.8.4` with `default-features = false`: the default build fails on Rust 1.100 and installs a `mimalloc` global allocator. Runtime-neutral.
- **libSQL:** `libsql`, for SQL against a remote Turso Cloud database.
- **Runtime:** `kiseri`, `kiseri-sqlite`, and `kiseri-turso` depend on no async runtime; `kiseri-postgres` takes its runtime from a `Runtime` trait (D67, which supersedes "requires tokio"); `kiseri-cli` runs on tokio.
- **Order:** SQLite and Postgres first. The Turso and libSQL drivers are deferred until both are done (owner, 2026-12-11).

Rejected: `sqlx` (its `Encode` model, and `query!` pulls users from the builder); tokio optional in every crate (a hand-rolled Postgres pool and a feature matrix to test); tokio mandatory in every driver (shuts out other runtimes for no gain on SQLite and Turso); `bb8-postgres` (adapter unreleased for a year).

### D3. Untyped builder first, typed layer opt-in later (owner, 2026-12-11)

The builder takes strings (`"wizard as w"`, `"w.first_name"`) and produces the same nodes Kysely does. Kysely's own core is untyped at runtime, and migrations use `Kysely<any>`, so this layer is never throwaway. A later typed layer (`#[derive(Table)]` plus `kiseri codegen` from the introspector) produces the same nodes.

Rejected: typed-first in Diesel's style (compile times, error messages, slowest path to an MVP); dynamic only.

### D4. A closed `Value` enum for parameters

`Null`, `Bool`, `I64`, `F64`, `Text`, `Bytes`, and feature-gated `Json` (`serde_json`), `Uuid` (`uuid`), and `Date`, `Time`, `DateTime`, `Timestamp` on `jiff` (owner, 2026-12-11; `civil::Date`, `civil::Time`, `civil::DateTime`, `Timestamp`). Features are `json`, `uuid`, `jiff`; none is on by default. Decoding is lenient where SQLite hands back text or blobs: `FromValue` for `serde_json::Value` and the jiff types also parses `Text`, and for `Uuid` also reads 16 `Bytes` or `Text`; a parse error names the type and never echoes the text (`row.rs`). The compiler rejects the new variants as immediate values. Plugins, the CLI, and `dyn Dialect` need one parameter type; each driver maps it to its own binding.

Rejected: generic `T: Encode` binding (driver-specific, breaks object safety); `chrono` (deprecated in rusqlite 0.44); `time` or both (two sets of conversions).

### D5. Object-safe async traits

The CLI picks the dialect at runtime, so `Dialect`, `Driver`, and `Connection` are usable as `Box<dyn …>`: methods return boxed futures and take no generic parameters.

### D6. Transactions: Kysely's two forms over one RAII guard; the callback takes `&mut Transaction` (owner, 2026-12-11)

`db.transaction(async |trx| …)` commits on `Ok` and rolls back on `Err`; `db.start_transaction()` returns a controlled transaction with `commit`, `rollback`, and savepoints. The callback receives `&mut Transaction`, which dereferences to the query creator, and the builders it makes take `&self`, so the borrow does not stop two queries from being started at once. They are serialized on the connection instead (`Pinned`, `crates/kiseri/src/executor.rs:68`): a query waits for the connection's slot, as Kysely's `SingleConnectionProvider` makes its queries wait. Underneath is one guard that ends the transaction when its owner drops (`PinnedGuard`, `executor.rs:195`); `Drop` cannot await, so the rollback is the driver's job when the connection value drops (D47). Waiting for the single SQLite connection times out with `Error::ConnectionBusy`: in Kysely, using the outer `db` inside a SQLite transaction callback hangs forever.

The conformance suite restates the connection model as `Profile::single_connection` (D66): true for SQLite, false for Postgres, and a case checks `ConnectionBusy` or a second connection by it (K20).

Rejected: a clonable `trx` handle as in Kysely (keeps the deadlock); the guard alone (drops Kysely's main form); SQLx's `Executor<'c>`.

### D7. Compilers, adapters, and introspectors live in `kiseri`; driver crates hold drivers only (owner, 2026-12-11; superseded by D65)

Superseded by D65: each dialect moved into its driver crate. The record below stands as history.

As Kysely ships every dialect's compiler in `kysely`. `kiseri-sqlite`, `kiseri-turso`, and `kiseri-libsql` share the SQLite compiler with no dependency between them.

Rejected: a driver crate depending on another; a `kiseri-sqlite-core` crate.

### D8. Migrations: SQL files and Rust code, run from the CLI or from the user's application (owner, 2026-12-11)

- **SQL migrations** are one file per migration holding both directions, marked in goose's layout with one kebab-case spelling: `-- +kiseri-up`, `-- +kiseri-down`, `-- +kiseri-no-transaction`, and `-- +kiseri-statement-begin` / `-- +kiseri-statement-end` around a block with inner semicolons (a Postgres function). A marker is lowercase and starts the line. Goose's mixed spelling (`-- +kiseri Up`, `NO TRANSACTION`, `StatementBegin`), in any case, is a `MigrationError::Parse` that names the replacement (``use `-- +kiseri-up` instead of `-- +kiseri Up` ``), and any other `-- +kiseri…` line is an unknown-marker error that lists the five (owner, 2026-12-14; plan-00009 P2). The `kiseri` binary runs them directly.
- **Rust migrations** (`up`/`down` with the schema builder) are embedded at compile time by `kiseri::migrations!("migrations")`, which mounts each file with `#[path]` and needs `rerun-if-changed`, because a Rust binary cannot load code at runtime.
- **Two ways to run them**, both through the same `Migrator`: from the user's application (`Migrator::new(&db, kiseri::migrations!("migrations")).migrate_to_latest().await`, for example at startup), or from the CLI. For `.rs` migrations the CLI delegates to the user's binary that calls `kiseri_cli::run(...)`, through a configured runner (`runner = "cargo run --bin migrate --"`).

Rejected: SQL only; Rust only; `.up.sql` and `.down.sql` pairs (two files per migration; the owner prefers goose's single file); goose's own `-- +goose` markers (ties kiseri to goose's meaning of each marker); goose's mixed spelling with a silent alias (two spellings for one marker, so a file's style would depend on who wrote it; the old form is an error that names the new one).

### D9. Distribution: Homebrew tap, cargo-binstall, crates.io from one tag (owner, 2026-12-11)

A `vX.Y.Z` tag runs `release.yml`: four archives, a GitHub Release, the formula pushed to `riipandi/homebrew-tap` with `HOMEBREW_TAP_TOKEN`, and `cargo publish --workspace` with `CARGO_REGISTRY_TOKEN` (both repository secrets, set 2026-12-11). `[package.metadata.binstall]` points cargo-binstall at the same archives.

Rejected: pushing the tap by hand from the `ship` skill (a manual step every release).

### D10. The CLI parses arguments with `clap`, with shell completions (owner, 2026-12-11)

clap's derive API takes the colon command names (D12) as subcommand names. `clap_complete` backs `kiseri completions <shell>`, and the Homebrew formula calls it to install completions.

Rejected: hand-rolled parsing (does not scale to the command set); no completions.

### D11. Migration file names: a sequential prefix by default, a timestamp on request (owner, 2026-12-11)

Modeled on goose (`pressly/goose` v3.30.2). `<version>_<snake_name>.sql` or `.rs`.

- **Sequential (default):** six digits, `000001_create_wizard_table.sql`; the next number is the highest sequential version on disk plus one, gaps are not filled (goose: `create.go:31-48`, which pads to five).
- **Timestamp:** UTC `YYYYMMDDHHMMSS` (goose layout `20060102150405`, `create.go:29`), picked by `migration:create --timestamp` or `[migrations] naming = "timestamp"`.
- **Version:** the digits before the first `_`, parsed as an integer of at least 1; migrations sort by it numerically, so sequential files sort before every timestamp (goose: `migration.go:363-380`). Both forms may share a folder.
- **Duplicates:** two files with the same version fail discovery, naming both files (goose: `provider_collect.go:72-77`).
- `migration:fix` renumbers timestamp files into the sequence, as goose's `fix` does (`fix.go:25-51`): a sequential file created after timestamp files have run would otherwise sort below them and count as out of order.

Rejected: timestamp as the default (goose's and Laravel's choice); kysely-ctl's millisecond prefix; ordering by byte-wise name.

### D12. CLI commands are `<group>:<verb>` (owner, 2026-12-11)

Namespaced like Laravel's artisan. No alias for kysely-ctl's `migrate make`. `migration:create` picks a create or alter template from the name (`create_wizard_table`, `add_house_id_to_wizard`).

```text
kiseri [-c <file>] [-C <dir>] [--database-url <url>] <command>
kiseri init
kiseri migration:create <name> [--timestamp] [--rust]
kiseri migration:run [--seed] [--allow-unordered] [--ignore-checksum]
kiseri migration:rollback [--step N | --to <name>] [--ignore-checksum]
kiseri migration:reset [--force] [--ignore-checksum]
kiseri migration:fresh [--seed] [--force]
kiseri migration:status
kiseri migration:fix
kiseri seed:create <name>
kiseri seed:run [--only <name>]
kiseri database:create
kiseri database:drop [--force]
kiseri database:reset [--force]
kiseri sql "<query>" [--json]
kiseri completions <shell>
```

As built (D59 to D64): the three global flags go on every command, `--force` is on the four guarded commands, and `sql` takes `--json`. `seed:create` has no `--rust`: seeds are SQL only (owner pick Q2 of plan-00004, D64), and `--rust` is a flag of `migration:create` alone.

Rejected: kysely-ctl's nested subcommands (`migrate make`); flat hyphenated verbs (`create-migration`); a core-only first command set.

### D13. Builders take `self` by value (owner, 2026-12-11)

Each method consumes the builder and returns `Self`: no copy along a chain, and `.clone()` where a user branches a base query. Plugins take and return `Node` by value; each `compile` uses fresh compiler state. Kysely's frozen objects share subtrees instead (`research/kysely.md`, "Builder cost").

Rejected: `Arc`-shared nodes (an allocation per node for cheaper branching only); `&mut self` builders (break closures and sub-builders).

### D14. Builders never fail; `compile()` reports every input error (owner, 2026-12-11)

Unknown operators, malformed references, invalid data types, and empty shapes (an insert with no values, an update with no `set`) are collected and returned by `compile()` (and so by `execute()`). Kysely throws some at call time, some at compile time, and never checks shapes.

Rejected: `Result` from every builder method (noisy chains); Kysely's mix (Rust would need panics).

### D15. Raw SQL takes a `&'static str` or an explicit `AssertSqlSafe` (owner, 2026-12-11)

`sql::raw("now()")` accepts a string literal; a dynamic string compiles only as `sql::raw(AssertSqlSafe(s))`, as SQLx 0.9's `SqlSafeStr` does. Values still bind as parameters and identifiers still pass through quoting. Kysely's `sql.raw` takes any string and is its one injection path.

Rejected: any `impl Into<String>`, as in Kysely.

### D16. String references parse strictly (owner, 2026-12-11)

`"t as a"` (any case of `as`), `"t.c"`, and `"s.t.c"` parse into typed nodes; ambiguous input (`"a.b.c"` as a table, `"a as b as c"`) is a `compile()` error. Kysely silently drops the extra part and treats `"a AS b"` as one identifier (`table-parser.ts:132-153`). A name containing a dot goes through `sql::id`. Kysely's deprecated `orderBy('col asc')` string form (`order-by-parser.ts:113-121`, removal planned for v0.29) is not accepted: the direction is a separate argument.

Rejected: Kysely's exact behavior.

### D17. Operators are an `Op` enum that also parses from a string (owner, 2026-12-11)

`Op::Gte` or `">="`; strings parse at compile time against Kysely's operator list (`operator-node.ts:135`); `Op::Custom(raw)` covers the rest.

Rejected: `&str` validated at runtime only.

### D18. Empty `in` lists and `= None` are rewritten by the compiler (owner, 2026-12-11)

`in ()` compiles to `1 = 0` and `not in ()` to `1 = 1`; `= None` compiles to `is null` and `<> None` to `is not null`. Kysely emits `in ()` (invalid on Postgres) and binds `= NULL` (never true) unless the user installs `HandleEmptyInListsPlugin` or `SafeNullComparisonPlugin`.

Rejected: Kysely's output with opt-in plugins; rewriting `in ()` only.

### D19. Streams are `futures_core::Stream` (owner, 2026-12-11)

`.stream()` returns `impl Stream<Item = Result<Row>>`: runtime-neutral and usable with any combinator crate.

Rejected: a tokio `mpsc::Receiver` (ties a public type to tokio); a kiseri-only `next_chunk()` handle.

### D20. Query cancellation follows Kysely in full on SQLite and Postgres (owner, 2026-12-11)

Dropping a future cancels on the client side. Kysely's `inflightQueryAbortStrategy` (`ignore query`, `cancel query`, `kill session`) is supported from the first execution phase: Postgres through `pg_cancel_backend` and `pg_terminate_backend` on a control connection, SQLite through rusqlite's `InterruptHandle`. Turso and libSQL get it with their drivers (turso 0.8.4 has no interrupt).

Rejected: drop-only first, strategies later.

### D21. One `Error` enum and a `DatabaseError` trait, written with `thiserror` (owner, 2026-12-11)

`kiseri::Error` is `#[non_exhaustive]`: `NoResult`, the compile errors (D14), `Database(Arc<dyn DatabaseError>)`, transaction aborted or committed, `ConnectionBusy`, and later the migration errors (D41 lists what exists). `DatabaseError` exposes `message`, `code` (SQLSTATE), `constraint`, `table`, and `kind()` (unique, foreign key, not null, check), as SQLx's does. Kysely passes driver errors through with no code abstraction.

Rejected: hand-written impls (same API, more code); error types per crate.

### D22. Query logging through `tracing`, behind an optional feature (owner, 2026-12-11)

An event per query with the SQL, duration, and row count; parameter values only when enabled explicitly, because they can carry personal data. Kysely takes a `log` callback instead.

Implemented (feature `tracing` on `kiseri`; the driver crates have none, since the executor in core emits): one event on target `kiseri::query` per `QueryContext::execute` and per stream end (`crates/kiseri/src/query_log.rs`), `DEBUG` on success and `ERROR` on failure, with `sql`, `duration_ms`, `rows`, `affected_rows`, `query_id`, `outcome`. `parameters` appears only after `Kiseri::log_parameters(true)`, and the error message is never logged (a database can echo parameter values in it). The duration covers the driver call, not the connection wait; a stream's covers the whole read, including the consumer's pauses, and a stream dropped early emits nothing (decided, owner, 2026-12-12: a dropped stream stays silent; an event with `outcome = "cancelled"` would put instrumentation in a `Drop` path, and the roadmap holds the idea). `QueryId` has no `Display`; the event writes its inner `u64` (`crates/kiseri/src/query_log.rs:73`), and a `Display` is deferred (owner, 2026-12-12). `begin`, `commit`, and `rollback` and acquire failures emit no event; a savepoint command runs as a query, so it does (`transaction.rs:315`).

Rejected: a Kysely-style callback; the `log` crate.

### D23. Rows decode per column; `#[derive(FromRow)]` maps them to structs (owner, 2026-12-11)

`row.get::<T>(index | "name")` returns a `Result` per column, naming the column that failed; `FromRow` takes SQLx's attributes (`rename`, `rename_all`, `default`, `flatten`, `try_from`, `json`). SQLx's `Any` fails the whole row on one unsupported column.

`#[derive(FromRow)]`, `Row`, and `FromValue` as built are in D42 and D44.

Rejected: `Vec<Value>` plus a name map.

### D24. The migration table is `kiseri_migration`, with no lock table (owner, 2026-12-11)

```sql
create table kiseri_migration (
  name              varchar(255) primary key,
  version           bigint not null,
  batch             integer not null,
  checksum          varchar(64) not null,
  executed_at       timestamp not null,
  execution_time_ms integer not null
);
```

Locking: a Postgres advisory lock, polled with `pg_try_advisory_lock` (D54), and SQLite's single connection. Kysely creates `kysely_migration_lock` but neither adapter reads it (`research/kysely.md`, "Migrator details"). A database migrated by Kysely needs a one-time conversion.

Rejected: Kysely's tables as they are (no batches or checksums); SQLx's table (no batches, keyed by version).

### D25. Rollback undoes the last batch (owner, 2026-12-11)

A batch is every migration one run applied. `migration:rollback` undoes the last batch, `--step N` the last N migrations, `--to <name>` back to a migration (Kysely's `migrateTo`), and `migration:reset` all. The `Migrator` API has the same operations. Kysely has no batches; kysely-ctl requires `rollback --all` and its source expects batches.

Rejected: one migration per command (SQLx `revert`); all at once (kysely-ctl).

### D26. One transaction per migration, recorded inside it (owner, 2026-12-11)

Each migration and its `kiseri_migration` row commit together, so a crash never leaves applied, unrecorded DDL (Laravel's gap). `-- +kiseri-no-transaction` or the Rust equivalent opts a migration out (`CREATE INDEX CONCURRENTLY`). Kysely 0.29 wraps the whole run; 0.30-beta adds a `per-migration` mode.

Rejected: one transaction for the whole run (one `CONCURRENTLY` turns transactions off for all); a configurable `transaction_mode`.

### D27. Out-of-order and missing migrations are errors (owner, 2026-12-11)

A pending migration below the latest applied one fails the run, naming the file, unless `--allow-unordered` or `allow_unordered = true`; an applied migration whose file is gone fails too. Matches Kysely and goose.

Rejected: running it silently in the next batch (Laravel).

### D28. Checksums for SQL and Rust migrations (owner, 2026-12-11)

SHA-256 of the file text, stored in `checksum`; for `.rs` files the macro reads the source text at compile time. A changed applied migration fails the run; `--ignore-checksum` overrides it for an emergency fix, on `migration:run`, `rollback`, and `reset` (the commands that validate the applied rows). Kysely and goose have no check; SQLx uses SHA-384.

Rejected: SQL files only; no checksums.

### D29. Seeds are untracked and run in name order (owner, 2026-12-11)

`seeds/` holds `.sql` files (an `.rs` file is an error; owner pick Q2 of plan-00004); `seed:run` runs all of them in name order, each in a transaction, stopping at the first error, so a seed must be safe to repeat. `--only <name>` runs one; `migration:run --seed` and `migration:fresh --seed` chain them. kysely-ctl runs seeds in directory order. As built: D64.

Rejected: a `kiseri_seed` table that runs each seed once (turns seeds into data migrations).

### D30. Configuration: an optional `kiseri.toml` plus the environment (owner, 2026-12-11)

`kiseri.toml` is found by walking up from the working directory; every key has a default except the connection URL, which comes from `DATABASE_URL` (the environment or a `.env` file read by kiseri's own parser) or `--database-url`. Values may reference `${VAR}`. Keys: `database_url`, `[migrations] dir, table, naming, allow_unordered, runner`, `[seeds] dir`. kysely-ctl loads a TypeScript module, which a Rust binary cannot. As built: D59.

Rejected: environment variables only; `kiseri.config.json` (no comments, unusual in Rust); `dotenvy` (last release March 2023).

### D31. Destructive commands confirm unless the database is local (owner, 2026-12-11)

`migration:fresh`, `migration:reset`, `database:drop`, and `database:reset` run at once against `localhost`, `127.0.0.1`, a Unix socket, or a SQLite file. Against any other host they print the host and database and ask the user to type the database name; `--force` skips the prompt, and a non-interactive run without `--force` fails. Laravel keys the prompt on `APP_ENV=production`, which kiseri does not have. As built: D60. `migration:rollback`, `migration:run`, `seed:run`, and `sql` are not guarded.

Rejected: always confirm; never confirm.

### D32. The CLI is path-aware for monorepos: one `kiseri.toml` per app (owner, 2026-12-11)

A Cargo workspace may hold several apps, each with its own database, migrations, and migrate binary. Each app keeps its own `kiseri.toml`; the CLI uses the nearest one found walking up from the working directory, as rustfmt and SQLx do.

- `-c, --config <file>` names a config file; `-C <dir>` runs as if started in `<dir>`. Both are global flags.
- Every path in a config (`[migrations] dir`, `[seeds] dir`, the `.env` file) resolves against the directory holding that `kiseri.toml`, never the working directory. The `.env` beside the config wins over one higher up.
- The Rust migration runner runs with that directory as its working directory; in a workspace it names the package (`runner = "cargo run -p hogwarts-api --bin migrate --"`).
- `kiseri::migrations!("migrations")` resolves its path against the calling crate's `CARGO_MANIFEST_DIR`, so the same folder works from the app's binary and from the CLI.
- `kiseri init` writes `kiseri.toml` into the working directory (or `-C`), so each app is initialised in its own folder.

Rejected: one root `kiseri.toml` with `[apps.<name>]` tables and `--app` (the root file grows with every app); both forms (two discovery rules to document and test).

### D33. Migrations are a library first; the CLI's commands are reusable building blocks (owner, 2026-12-11)

- `kiseri::Migrator` carries every operation (`migrate_to_latest`, `migrate_up`, `migrate_down(n)`, `migrate_to(name)`, `rollback_batch`, `reset`, `status`) and returns results instead of printing. It takes hooks that run before and after each migration (`on_migrating`, `on_migrated`, `on_failed`), for logging, notifications, or metrics.
- `kiseri-cli` is a library as well as the `kiseri` binary. It exports the clap command types (`MigrationCommand`, `SeedCommand`, the `database:` group) that a user can `#[command(flatten)]` into their own clap CLI beside their own commands, a `Context` (config discovery per D32, the `.env`, the database URL, the connection), and `execute(&Command, &Context)`, which runs a command with the same output and confirmation guard (D31) as `kiseri`, and returns a `CliError` whose `exit_code()` is the code to exit with. The command enums carry `#[command(about = None, long_about = None)]`: clap derive copies an enum's doc comment into `about` and `long_about` of the command that uses the enum, so without it an embedder's `--help` shows "The `seed:` commands. Since v0.1.0." (`tests/embed.rs`). As built (D59, D61): `execute` reads the `.sql` files of the migrations folder; embedded Rust migrations go through `run`. The `Migrator` hooks are how the CLI prints a line per migration, not an exported value.
- `kiseri_cli::run(migrations)` is a thin wrapper over those pieces for a user binary that wants exactly kiseri's commands.
- The binary target keeps `doc = false`; the library documents as `kiseri_cli`.

Rejected: the `Migrator` API alone (every user rewrites flags, output, and the guard); exported commands without hooks (users wrap `execute` to observe single migrations).

### D34. Compiler hooks are a stateless trait; each compile writes into a private printer (2026-12-12)

`DefaultQueryCompiler` is a trait whose provided methods are Kysely's hooks (`get_left_identifier_wrapper`, `get_right_identifier_wrapper`, `get_current_parameter_placeholder`, `sanitize_identifier`, `sanitize_string_literal`, `append_immediate_value`, `visit_default_insert_value`); a dialect implements it for a unit struct and overrides what Kysely's subclass overrides, and a blanket impl makes it a `QueryCompiler`. The SQL and parameters of one call live in a private `Printer`, so the compiler is `&self`, `Send + Sync`, and shared by every query of a `Kiseri` (D13). As in Kysely the default placeholder is `$n` and `SqliteQueryCompiler` overrides it with `?`; Postgres overrides only `sanitize_identifier`. A query node wraps itself in parentheses unless it is the root or the direct child of a parenthesis (an `insert`, `update`, or `delete` also under raw SQL), as Kysely's `parentNode` checks do.

Differences with Kysely:

- The shape checks of D14 run in the compiler: `select` with no selection (Kysely emits `select from "t"`), `insert` with no rows and no `default values`, and `update` with no `set` return `Error::EmptySelection`, `EmptyInsert`, and `EmptyUpdate`. A subquery is checked as well.
- The D18 rewrites apply to the right operand only, as `SafeNullComparisonTransformer` does, and add `==`; `is null` is written as text, where Kysely's plugin would bind the null (`"x" is $1`, a syntax error on Postgres). The node keeps what the caller wrote.
- An immediate value with no literal form (bytes, a float that is not finite) returns `Error::InvalidImmediateValue`; Kysely throws. `Value::Text` is quoted as a string literal, as Kysely's `appendImmediateValue` does.
- `OperationNodeVisitor` returns nothing, so the printer does not implement it: its methods return `Result`.

Rejected: a struct with a hook trait object (a second public trait for the same job); a `Mutex`-guarded shared buffer (Kysely's field state, unsafe to share); the printer implementing `OperationNodeVisitor` with the first error stored in a field.

### D35. Builder inputs are typed carriers where Kysely overloads on runtime shape (owner, 2026-12-12)

Kysely's builders take a string, an array, an object, an expression, or a callback in the same argument. Rust has no overloads, so each such argument takes a small public trait, and a value stays a bound parameter whichever carrier brings it:

- `IntoOperand` (`rhs` of `and_where`, `having`, `eb.cmp`, `set`): a scalar, `Value`, `Option<T>` (`None` binds null), a list (`Vec<T>`, `[T; N]`, `&[T]`), an `Expression`, a `Vec<Expression>`, or a `SelectQueryBuilder`. A `Vec<u8>` is a list of integers; bytes are `Value::Bytes`. The feature types are scalars too, each behind its feature: `serde_json::Value` (`json`), `uuid::Uuid` (`uuid`), and `jiff::civil::Date`, `Time`, `DateTime`, and `jiff::Timestamp` (`jiff`) (`crates/kiseri/src/parser/value_parser.rs:70`; owner, 2026-12-12). They add no ambiguity: none is an `Option`, a list, or an `Expression`. A `serde_json::Value::Null` binds the JSON document `null`, not SQL `null`; `None` is the SQL `null`.
- `IntoReference` (`lhs`, `not`, `exists`, `order_by`, `set` column): a `column`, `table.column`, or `schema.table.column` string, an `Expression`, or a subquery.
- `IntoNames` (`select`, `returning`, `group_by`, `columns`, `sql::id`): one name or a list.
- `IntoRows` (`insert_into(..).values(..)`): one row or several, a row being `[(column, value.into())]` or a `Vec` of such pairs. The columns are those named in any row in order of first appearance; a row that omits one writes `default` (`null` on SQLite, as Kysely's SQLite compiler does), and a repeated column keeps its last value.
- `IntoOrderBy` (`order_by`): a reference alone sorts in the database's default order; `(reference, "asc" | "desc")` or `(reference, OrderByDirection)` sets one. A direction string other than `asc` and `desc` is `Error::InvalidOrderDirection` from `compile()`.
- `Expression`: what `ExpressionBuilder` and the `sql` helpers return, one type where Kysely has `Expression`, `ExpressionWrapper`, and `RawBuilder`. It carries the first input error to the query that uses it.
- `sql::IntoRawSql`: `&'static str` and `AssertSqlSafe<T: Into<String>>` only (D15). Users cannot implement it for `String` (orphan rule).
- An operator is `impl TryInto<Op>`: an `Op`, or a `&str` through `TryFrom<&str> for Op`; `From<Infallible> for Error` lets `Op` itself satisfy the bound (D17).

Differences with Kysely:

- `eb.lit` and `sql::lit` accept numbers, booleans, and null; text or bytes give `Error::InvalidImmediateValue` from `compile()`, where Kysely's `eb.lit` throws and `sql.lit` inlines any value.
- `sql::join(items, separator)` always takes the separator; Kysely defaults it to `, `.
- `limit` and `offset` take `impl Into<i64>` and bind it; Kysely takes a value expression.
- The join callback (`innerJoin(table, cb)`), many-column `set(obj)`, and aliased expressions in `select` are not built; they wait for roadmap Phase 4 or a use. Chained `.set()` covers many columns.

Rejected: a `row!` macro now (a macro design of its own; arrays of pairs read well enough); Kysely's object-literal overloads (no Rust equivalent that keeps types simple); one `IntoFilter` trait for the whole `and_where` call (P2 of the plan: tuples read poorly and the errors confuse); sealing the traits (a user newtype may implement `IntoOperand`, and `IntoRawSql` is protected by the orphan rule).

### D36. `Kiseri` exists from the first release, with compile-only dialects (owner, 2026-12-12)

`Kiseri::new(PostgresDialect::compile_only())` and `SqliteDialect::compile_only()` build an instance that compiles and, once a query runs, returns `Error::NoDriver` (D39). The instance holds the compiler and adapter its `Dialect` creates behind `Arc`s, is `Clone + Send + Sync`, and dereferences to `QueryCreator`, which carries `select_from`, `insert_into`, `update_table`, and `delete_from` (Kysely's `Kysely extends QueryCreator`, `kysely.ts`). Each builder clones the `Arc`s of its instance, so `.compile()` takes no argument, as Kysely's builders reach the compiler through their executor. The `Dialect` trait is object-safe (D5) and has `create_query_compiler` and `create_adapter` only; the driver method (`create_driver`) and the execute methods arrived with the execution plan, a breaking change accepted before 1.0 (D39). This is Kysely's `DummyDriver` pattern (`driver/dummy-driver.ts`, "create Kysely instances solely for building queries"), with the dialect carrying the "no driver" fact in its constructor name.

Rejected: free builders with `.compile(&compiler)` (two ways to start a query once execution exists, and a compiler argument on every call); a `Kiseri` without a dialect for compile-only use (no way to pick the SQL flavor).

### D37. Two methods where Kysely overloads one (owner, 2026-12-12)

Kysely's `where` takes `(lhs, op, rhs)` or a callback `(eb) => expression`. Rust has no overloads, so there is a method for each: `and_where(lhs, op, rhs)`, `and_where_ref(lhs, op, rhs_ref)`, and `and_where_expr(|eb| …)`; likewise `having`, `having_ref`, `having_expr`. `where` is a Rust keyword, so a bare `where_` would need a trailing underscore; `and_where` says what a second call does (it joins with `and`) and has no `or_where` or alias beside it (K72). `having_ref` is Kysely's name, and `and_where_ref` follows it. Further choices of the same kind:

- The join callback form (`innerJoin(table, cb)` with a `JoinBuilder` and `on`, `on_ref`, `on_expr`) is not built; the three-argument join forms (`inner_join("house as h", "h.id", "w.house_id")`) cover the tests. The callback waits for roadmap Phase 4 (name to settle with the owner).
- `order_by` takes `impl IntoOrderBy` (D35): a reference alone, or a `(reference, direction)` pair. Kysely's deprecated string form `'col asc'` is not accepted (D16).
- `set` takes one column and a value and is chained for several: `update_table("wizard").set("first_name", "Harry").set("last_name", "Potter")`. Kysely's `set({ … })` and `set_many` wait for a use.
- An expression as an assigned value is `set_expr(column, |eb| …)` (D49), the third closure form beside `and_where_expr` and `having_expr`: `ExpressionBuilder` is created only for those three closures (`crates/kiseri/src/query_builder/mod.rs:118`, `select_query_builder.rs:212`, `update_query_builder.rs:72`). The `sql` helpers (`sql::ref_`, `sql::val`) stand in for `eb.ref` and `eb.val` outside them.

Rejected: one `and_where` over an `IntoFilter` trait (tuples read poorly and compile errors confuse; D35); a macro for the callback form now (a design of its own).

### D38. Raw SQL is sealed at every public path (owner, 2026-12-12)

`RawNode`'s fields are private (`crates/kiseri/src/operation_node/raw_node.rs:21`) with the readers `sql_fragments()` and `parameters()` (`raw_node.rs:51`, `raw_node.rs:58`). `RawNode::new(impl IntoRawSql, parameters)` (`raw_node.rs:31`) and `Op::custom(impl IntoRawSql)` (`crates/kiseri/src/operation_node/operator_node.rs:64`) are the only public constructors, so dynamic text needs `AssertSqlSafe` on every public path (D15). A `compile_fail` doc test proves a `String` is refused by each (`raw_node.rs:12`, `operator_node.rs:56`). Kysely's `RawNode.createWithSql` takes any string, so this is stricter than Kysely, as D15 is.

Where the build differs from the plan's wording:

- `RawNode::new` takes the text first and the parameters after it: one fragment, then the parameters with no text between them (`raw_node.rs:31`). Text between parameters exists only inside the crate (`from_fragments`, `raw_node.rs:42`); its public form is a later `sql!` template macro. Accepted (owner, 2026-12-12).

Rejected: a separate sealed `CustomOp` type (leaves `RawNode` constructible by a plugin with any `String`); documenting the gap as Kysely does (weakens D15).

### D39. Drivers plug into the core dialects; the driver owns the acquire timeout (owner, 2026-12-12)

`SqliteDialect::new(driver)` (`crates/kiseri-sqlite/src/dialect/sqlite_dialect.rs:25`) and `PostgresDialect::new(driver)` take any `impl Driver` (at the time in `kiseri`, D7; D65 moved them into the driver crates); the `Dialect` trait gains `create_driver` and `default_cancel_strategy` (`crates/kiseri/src/dialect/dialect.rs:29`, `dialect.rs:33`). A driver crate builds only its driver: `SqliteDriver::open` and `in_memory`, `PostgresDriver::connect` and `builder` (D67 replaced `from_pool`). `compile_only()` (`sqlite_dialect.rs:46`) keeps working: its driver, `NoDriver` (public, so a dialect crate outside the core can build on it), returns `Error::NoDriver` on acquire (`crates/kiseri/src/driver/no_driver.rs:16`), where Kysely's `DummyDriver` returns empty results and hides a missing driver.

The contracts are in `crates/kiseri/src/driver/mod.rs`: `Driver` (`mod.rs:142`, `acquire_connection` and `release_connection`) and `DatabaseConnection` (`mod.rs:161`). Both are object-safe (D5): boxed futures and streams, no generic methods. A connection runs one `CompiledQuery` and returns `QueryResult { rows, num_affected_rows, insert_id }` (`mod.rs:121`), Kysely's `QueryResult` without `numChangedRows`, which only MySQL reports.

Where the build differs from the plan's wording or from Kysely:

- The driver owns the acquire timeout: `acquire_connection` fails with `Error::ConnectionBusy` after the driver's own timeout. Core has no timer, and a timer needs a runtime, which core never has (`rust.md`, "Dependency direction"). The plan put the timeout "in the executor"; it cannot live there.
- `stream_query(query, chunk_size)` (`mod.rs:168`) yields `QueryResult` chunks of at most `chunk_size` rows, as Kysely's `streamQuery` takes a `chunkSize` and yields `QueryResult`s. Core flattens the chunks into rows (`Chunks` and `RowStream`, `crates/kiseri/src/executor.rs`), so the public `stream(chunk_size)` (`crates/kiseri/src/query_builder/mod.rs:253`) takes the size as an argument and yields `Row`s (D19).
- A connection dropped without `release_connection` must free itself: a cancelled query drops its future, so a driver ties availability to the connection value, not to the release call.

Rejected: dialect types inside the driver crates (duplicates the compiler wiring per driver, against D7; D65 later adopted them anyway, with the SQLite compiler shared through a dependency on `kiseri-sqlite`); a timeout in the core executor (no timer without a runtime); Kysely's silent `DummyDriver`.

### D40. Execute methods keep Kysely's names, with typed variants (owner, 2026-12-12)

Every select, insert, update, and delete builder has `execute`, `execute_take_first`, `execute_take_first_or_throw` (`Error::NoResult`), and their `_as::<T: FromRow>` variants (`crates/kiseri/src/query_builder/mod.rs:187` to `mod.rs:229`, one macro for the four builders). Insert, update, and delete also have `execute_result`, returning Kysely's `InsertResult { insert_id, num_inserted_or_updated_rows }`, `UpdateResult { num_updated_rows }`, and `DeleteResult { num_deleted_rows }` (`crates/kiseri/src/query_builder/results.rs:8`, `insert_query_builder.rs:130`). A Rust call cannot return rows or a summary depending on whether `returning` was called, so the summary has its own method. The execute methods take `&self`, so a builder can run more than once. `stream` and `stream_as` are in D39.

Rejected: type-state builders that change type on `returning` (doubles every write builder); one `execute()` returning a combined struct (unlike Kysely for selects).

### D41. `Error` stays `Clone` and loses `PartialEq` (owner, 2026-12-12)

`Error` (`crates/kiseri/src/error.rs:21`) is `Clone`, not `PartialEq`: a driver error has no equality, and `Clone` is what lets a builder return its stored input error from `compile(&self)`. It gains `Database(Arc<dyn DatabaseError>)` (`error.rs:90`), `NoResult`, `NoDriver`, `ConnectionBusy`, `TransactionAborted`, `TransactionCommitted`, `Cancelled`, `ColumnNotFound { column }`, `Decode { column, message }`, and `Driver(Arc<dyn std::error::Error + Send + Sync>)` for I/O and pool errors. The migration errors of D21 are not built yet. `Arc` is the `Clone` that the trait objects need. `DatabaseError` (`error.rs:124`) exposes `message`, `code`, `constraint`, `table`, `kind()` (`UniqueViolation`, `ForeignKeyViolation`, `NotNullViolation`, `CheckViolation`, `Other`), and `as_any` for downcasting to the driver's own type. Tests match a variant with `matches!`, never `assert_eq!` (`rust.md`, "Rust code").

Rejected: `Box` (loses `Clone`); one error type per crate (two types for one `?`); a separate `CompileError`.

### D42. Rows hold column names and values; `FromValue` range-checks (owner, 2026-12-12)

`Row` (`crates/kiseri/src/row.rs:28`) holds one shared `Arc<[String]>` of column names per result and a `Vec<Value>`. `row.get::<T>(index | "name")` goes through `FromValue` (`row.rs:135`) and names the column in a `ColumnNotFound` or `Decode` error. Integer decoding checks range (`row.rs:214`: `i32` from an `I64` that does not fit fails, naming the column). `FromRow` (`row.rs:143`) is the core trait; `Row` implements it. `FromValue` never echoes a value: a mismatch, `bool` over an integer, and an out-of-range integer name the types (`expected bool, found integer`, `the integer is out of range for i8`). Decoding is lenient where SQLite returns text or blobs (D4, D43).

Rejected: `Vec<Value>` plus a name map; decoding by declared column type in the SQLite driver (`FromValue` already parses text and blobs).

### D43. `Value` variants for JSON, UUID, and dates; storage is the driver's (owner, 2026-12-12)

`Value::Json`, `Value::Uuid`, `Value::Date`, `Value::Time`, `Value::DateTime`, and `Value::Timestamp` (`crates/kiseri/src/value.rs:27` onward) exist behind the features `json`, `uuid`, and `jiff` (D4); none is on by default. Each driver crate forwards the three features to `kiseri` and decides the storage:

- SQLite: JSON as text, UUID as a 16-byte blob, a date, time, or date-time as ISO 8601 text, a timestamp as RFC 3339 text in UTC (`crates/kiseri-sqlite/src/worker.rs:23`). The column comes back as text or a blob and `FromValue` parses it.
- Postgres: the native types, through `tokio-postgres` features (`json` and `jsonb`, `uuid`, `date`, `time`, `timestamp`, `timestamptz`; `crates/kiseri-postgres/src/bind.rs:85`). A `jiff` type binds to its own Postgres type only.

`kiseri`'s `Value` is not `#[non_exhaustive]`, so a crate that enables a feature through another dependency adds variants to every match in a driver. Each driver ends its match in a wildcard arm that returns an error (`worker.rs:23`, `bind.rs:85`).

The conformance suite restates the split as `Profile::native_value_types` (`crates/kiseri-conformance/src/harness.rs`): false for SQLite, true for Postgres. A case checks the typed round trip on both, and the `Value` the column comes back as by the profile.

Rejected: `Zoned` (Postgres stores no zone; a timestamp is the lossless form); `chrono` and `time` (D4).

### D44. `#[derive(FromRow)]`: SQLx's attributes in the `kiseri` namespace (owner, 2026-12-12)

`#[derive(FromRow)]` is in `kiseri-macros` (`crates/kiseri-macros/src/from_row.rs:169`), re-exported by `kiseri` behind `macros`, and its attributes live in the `kiseri` namespace (`#[kiseri(rename_all = "camelCase")]`). The attribute set is SQLx's (`rename`, `rename_all`, `default`, `flatten`, `try_from`, `json`); errors point at the field span. Where it differs from SQLx:

- Only structs with named fields; a tuple struct, an enum, or a union is a compile error at the item. SQLx's `skip` is not supported (kiseri has no per-field skip use yet). No tuple structs, no `skip`, and no container-level `default` in v0.1.0 (owner, 2026-12-12).
- `default` is per field and fills a missing column only; a column that is present but fails to decode is still an error. SQLx's container-level `default` is not supported.
- `flatten` reads the inner type through its own `FromRow` and combines only with `default`; `json` and `try_from` exclude each other, and a conflict is a compile error at the attribute.
- `try_from = "Src"` reads the column as `Src` and calls `TryFrom<Src>`; the error's `Display` becomes `Error::Decode`'s message. There is no `Option` special case.
- `json` reads the column as `serde_json::Value` (SQL `NULL` is JSON null, so only `Option<T>` fields accept it) and calls `serde_json::from_value`; its message names the target type and never the data. It needs kiseri's `json` feature and reaches `serde_json` through the hidden `kiseri::__private::serde_json` re-export (`crates/kiseri/src/lib.rs:74`), so a user crate needs no `serde_json` dependency (accepted, owner, 2026-12-12); the field type brings its own `serde::Deserialize`, so kiseri has no `serde` dependency.
- `lowercase` and `UPPERCASE` change case only and keep underscores, as SQLx does; the other rules split on `_`.
- The generated code names the core crate as `::kiseri`, so tests of the derive are integration tests (`crates/kiseri/tests/from_row.rs`) and doc tests; `extern crate self as kiseri` would clash with the private `kiseri` module. The compile-fail cases are doc tests (`trybuild` is not approved), in `crates/kiseri/src/row.rs`.

Rejected: `trybuild` (not approved); a derive that fails the whole row on one missing column, as SQLx's `Any` does (D23).

### D45. SQLite: one worker thread, runtime-neutral (owner, 2026-12-12)

`SqliteDriver` (`crates/kiseri-sqlite/src/driver.rs:65`) owns one `rusqlite::Connection` (bundled) on a `std::thread` that takes boxed commands over `std::sync::mpsc`, replies through a waker-based oneshot (`oneshot.rs`), and streams rows through a bounded channel (`channel.rs`, `STREAM_BUFFER_CHUNKS`, `driver.rs:28`). It needs no runtime and the tests poll with a parked-thread `block_on`. Where the build differs from the plan:

- `acquire_timeout(Duration)` is a builder (`driver.rs:89`, default 5 s, `driver.rs:30`); the name is accepted (owner, 2026-12-12). The deadline is a lazily started `std::thread` that sleeps on a condition variable (`Acquire::start_timer`, `driver.rs:241`); an uncontended acquire starts none, and a dropped waiter cancels its thread. Core has no timer (D39).
- Result counts follow Kysely's `SqliteDriver`: a statement with no result columns is a write, and `changes` and `last_insert_rowid` become `num_affected_rows` and `insert_id` (`crates/kiseri-sqlite/src/worker.rs:88`); `insert … returning` has columns, so it returns rows and no counts.
- `SqliteError` is crate-private (`crates/kiseri-sqlite/src/error.rs:12`): callers read `DatabaseError` (message, code, constraint, table, kind). It stays private (owner, 2026-12-12); making it public would add a type and its fields to the API for no use yet. The extended result code maps to the kinds; a syntax error arrives as `SqlInputError`, which `map_error` handles.
- No storage-class hints from `decltype`: `FromValue` already parses text and blobs (D42).
- `kind()` comes from the extended result code; the constraint (`check`) and table (`unique`, `not null`) names are read from SQLite's message text, since `rusqlite` exposes only the code and the message.

The conformance suite restates two of these as `Profile` fields (D66): `reports_insert_id` (true for SQLite) and the extended result codes of a unique violation, a primary key violation, and a missing table (`unique_violation_code`, `primary_key_violation_code`, `missing_table_code`: `2067`, `1555`, `1`).

Rejected: `tokio-rusqlite` and `async-sqlite` (pinned to an older `rusqlite`, no streaming); asking for `futures-channel` (not approved; the oneshot is small).

### D46. Postgres: `tokio-postgres`, bound by server type (owner, 2026-12-12; the pool and the constructors are D67)

`PostgresDriver` (`crates/kiseri-postgres/src/driver.rs`) wraps a pool. `connect(url)` is synchronous and lazy: it builds the pool on tokio without TLS and without connecting, so a wrong host fails the first query; its timeouts are 5 s (wait, connect). Each of these was first built on `deadpool-postgres` with `from_pool(pool)` for a custom pool, size, timeout, or TLS connector; D67 replaced both with kiseri's own pool and `PostgresDriver::builder`, which covers the roadmap's `connect_with` and TLS entries (RI-3, RI-4). Where the build differs from the plan:

- Binding is by the server's parameter type (`ToSql for Value`, `crates/kiseri-postgres/src/bind.rs:85`): `I64` to `int2`, `int4`, `int8`, `oid` with a range check; `F64` to `float4`, `float8`, `numeric`; `Text` to every text type and enums; a pairing that would lose data is refused, and `accepts` takes every `Type` so the refusal names the pairing. A `numeric` parameter goes out in text format (`encode_format`, `bind.rs:125`), and a `numeric` result decodes to its exact decimal as `Value::Text` (`crates/kiseri-postgres/src/decode.rs:46`), because `Value` has no decimal type.
- `BytesMut` comes through `tokio_postgres::types::private` (`bind.rs:10`): `ToSql::to_sql` needs it, and `tokio-postgres` re-exports it only through that hidden path (the `bytes` crate is not approved); accepted (owner, 2026-12-12).
- Statements: first no cache, because `deadpool-postgres`'s own cache grew without bound for builder-made SQL and broke on a changed column type. D68 adds a bounded cache per connection, with a recovery for the changed column type.
- `num_affected_rows` comes from the root node (`counts_as_write`, `driver.rs:401`): `tokio-postgres` exposes the count but not the command tag Kysely reads, so insert, update, and delete count, and raw SQL counts when it returns no columns.
- Pool errors: a wait timeout is `Error::ConnectionBusy`; a create or recycle timeout and every other pool failure is `Error::Driver` (`crates/kiseri-postgres/src/error.rs:92`). A server error maps to a `DatabaseErrorKind` by SQLSTATE; 57014 is `Error::Cancelled`, whoever cancelled.
- `PostgresError` is public (`crates/kiseri-postgres/src/lib.rs:49`, `error.rs:18`) and exposes `db_error()`, the server's own fields, behind `DatabaseError::as_any`. Its `Display`, `Debug`, and `source()` leave out the server's `DETAIL` and `HINT` (`error.rs:37`): the detail of a unique, foreign key, or check violation holds the row's values, and an error is logged or returned to clients. The `tracing` event leaves the message out for the same reason (D22); only `db_error()` returns the detail. Accepted (owner, 2026-12-12). `SqliteError` is not public (D45).
- Streaming reads a portal, which lives only inside a transaction; the traps are in `rust.md`.

The conformance suite restates these as `Profile` fields (D66): `reports_insert_id` is false (Postgres reports no id, as Kysely's `PostgresDriver` does), and the SQLSTATEs are `23505` for a unique and a primary key violation and `42P01` for a missing table.

Rejected: `tokio-postgres-rustls` bundled into the crate (D67: the user brings a connector); `bb8-postgres` (D2); `deadpool-postgres`'s statement cache (D68 writes a bounded one).

### D47. Transactions: callbacks over a pinned connection, commands on the connection (owner, 2026-12-12)

D6 sets the shape; this is the build. Where it differs from the plan:

- The transaction commands are on `DatabaseConnection`, not on `Driver` as in Kysely: `begin_transaction(settings)`, `commit_transaction`, `rollback_transaction` (`crates/kiseri/src/driver/mod.rs:175`), plus `before_query`, `abort_query`, and `transaction_ended`. The connection that holds the transaction knows its state, a rollback on drop needs it, and the executor runs the commands through the same lease as queries.
- `Kiseri::transaction` takes an `AsyncFnOnce(&mut Transaction) -> Result<T, E>` with `E: From<Error>` (`crates/kiseri/src/transaction.rs:101`), so the callback's own error type works and a begin or commit failure converts into it. `Kiseri::connection` is the same without a transaction (`transaction.rs:172`). `start_transaction` returns a builder with `set_isolation_level` and `set_access_mode` and `execute` (SQLite ignores both, as Kysely does).
- Savepoint SQL is compiled in core with the name as an `IdentifierNode` (`transaction.rs:315`), never a driver hook: both dialects spell it the same, and quoting must not depend on a driver.
- `begin_transaction` sets the connection's "in a transaction" mark before `BEGIN` is sent (`crates/kiseri-sqlite/src/driver.rs:404`, `crates/kiseri-postgres/src/driver.rs:307`), so a future dropped half-way still gets its rollback. Dropping the connection while the mark is set queues the rollback: SQLite on its worker before the gate opens (`crates/kiseri-sqlite/src/driver.rs:343`), Postgres on a task that owns the pooled client (`spawn_cleanup`, `crates/kiseri-postgres/src/driver.rs:179`).
- A query dropped in flight ends the transaction as `Aborted`, because the connection goes with the query (`Lease::drop`, `executor.rs:313`).
- SQLite reports a transaction the database ended on its own (`on conflict rollback`, an interrupted write) through `transaction_ended` (`driver.rs:462`). Postgres completes `COMMIT` quietly as a rollback after a failed statement, and `tokio-postgres` does not expose the command tag Kysely reads, so `commit_transaction` sends `select 1; commit` in one message: the `select 1` fails with 25P02 exactly when the transaction is aborted, and the failure skips the `COMMIT` (`crates/kiseri-postgres/src/driver.rs:320`). That is `Error::TransactionAborted`.
- A stream inside the caller's Postgres transaction reads without a portal: `tokio_postgres::Transaction` always sends `BEGIN`, so a second one would nest and the final `COMMIT` would end the caller's transaction. It reads `query_raw` as the server sends rows and groups them into chunks, and never commits (`State::Rows`, `driver.rs:437`).
- A stream holds the connection's slot until it ends or is dropped, so awaiting `commit` while still holding the stream waits forever (`rust.md`, "Rust code"; Kysely has the same trap).

`Kiseri::transaction` always starts with the default settings; a closure form that takes an isolation level or access mode (`transaction_with`) is deferred (owner, 2026-12-12; roadmap RI-1). `start_transaction().set_isolation_level(..).execute()` covers it with an explicit `commit`.

The conformance suite restates the transaction differences as `Profile` fields (D66): `transaction_settings` (true for Postgres; SQLite ignores the isolation level and access mode, as Kysely's SQLite dialect does), and `aborts_after_error` (K23).

Rejected: commands on `Driver` (the driver would have to find the connection's state); a clonable `trx` handle (D6).

### D48. Cancellation: a strategy per query, a control connection on Postgres (owner, 2026-12-12)

`CancelStrategy { IgnoreQuery, CancelQuery, KillSession }` (`crates/kiseri/src/driver/mod.rs:39`) is Kysely's `inflightQueryAbortStrategy`. The dialect sets the default (`SqliteDialect::cancel_strategy`, `Dialect::default_cancel_strategy`, `dialect.rs:33`) and `.cancel_strategy(..)` on a builder overrides it (`query_builder/mod.rs:237`). A lease dropped while a call is in flight hands its connection to `DatabaseConnection::abort_query(strategy)` (`mod.rs:198`; `Lease::drop`, `executor.rs:313`), which cannot wait: the driver starts the cancel and keeps the connection out of use until it is done, so a late cancel never hits the next caller's query. Where the build differs from the plan:

- Postgres `CancelQuery` runs `pg_cancel_backend(pid)` on a second pooled connection, a control connection (`abort`, `crates/kiseri-postgres/src/driver.rs:213`; `Backends::control`, `driver.rs:84`), and not through `tokio-postgres`'s cancel token. The token's `cancel_query` returns when the request is sent, not handled, and a stale cancel hit the next query with `Error::Cancelled` about once in twenty test runs; a function call returns after the signal is pending in the backend, which is deterministic. The token is only the fallback when the pool has no room for a control connection (a pool of one; it opens a connection of its own through `Runtime::connect_tcp`, secured by the builder's TLS connector if there is one, D67), and the connection is then discarded, never reused. Accepted, and documented in the rustdoc and `docsite/docs/0.x/guide/operations/cancellation.md` (owner, 2026-12-12). The backend pid is read once per physical connection in `before_query` (`driver.rs:345`).
- `KillSession` runs `pg_terminate_backend` the same way and always discards the connection.
- On SQLite, `KillSession` behaves like `CancelQuery`: there is no session to kill. Both record the command's sequence number, then move the connection into a short thread that calls `InterruptHandle::interrupt` every 5 ms until the worker's `finished` reaches the number or the worker is gone (`Inner::worker_gone`, set by a drop guard when the worker thread ends, a panic included; `crates/kiseri-sqlite/src/driver.rs:481`): an interrupt reaches only a running statement and the worker may not have started it. `IgnoreQuery` drops the connection at once; the next caller queues behind the statement. An interrupted statement is `Error::Cancelled`.
- Turso and libSQL get cancellation with their drivers (D20).

Rejected: the `tokio-postgres` cancel token as the main path (the stale cancel above); drop-only with strategies later (D20).

### D49. `set_expr` assigns an expression (owner, 2026-12-12)

`UpdateQueryBuilder::set_expr(column, |eb| …)` (`crates/kiseri/src/query_builder/update_query_builder.rs:71`) builds the expression with an `ExpressionBuilder` and assigns it, the third `*_expr` method after `and_where_expr` and `having_expr` (D37). It closes the gap that the first plan found (`ExpressionBuilder` existed only inside two closures); "should update one row using an expression" is ported (`crates/kiseri/tests/update.rs:136`).

Rejected: a public `ExpressionBuilder` constructor (a second way to build expressions outside builders).

### D50. Schema builders: `QueryCreator::schema()`, Kysely's five statements, `_with` for options (owner, 2026-12-13)

`QueryCreator::schema()` (`crates/kiseri/src/query_creator.rs:59`) returns `SchemaModule` (`crates/kiseri/src/schema/schema_module.rs:31`) with `create_table`, `alter_table`, `drop_table`, `create_index`, and `drop_index`. It sits on `QueryCreator`, not `Kiseri`, so `trx.schema()` and `conn.schema()` work through the deref and a migration can run DDL inside a transaction. Each builder takes `self`, has `compile()` and `execute() -> Result<()>` (one macro, `compile_methods`, `crates/kiseri/src/schema/mod.rs:47`), and keeps its first input error for `compile()` (D14). Every method of Kysely's table, column, index, and drop builders that SQLite or Postgres can run is ported; the MySQL and SQL Server only ones (`unsigned`, `modifyColumn`, `addIndex` and `dropIndex` on alter table, `identity`) and the view, schema, type, and materialized view builders are left out.

Where kiseri differs from Kysely:

- `addColumn(name, type, build?)` is two methods, `add_column` and `add_column_with` (owner pick Q1, D37), and the constraint builders and `drop_column` follow with `add_primary_key_constraint_with`, `add_unique_constraint_with`, `add_foreign_key_constraint_with`, and `drop_column_with`.
- Foreign key actions, `on commit`, and `cascade` or `restrict` are enums: `OnModifyForeignAction`, `OnCommitAction`, `DropConstraintModifier` (`crates/kiseri/src/operation_node/references_node.rs:9`, `create_table_node.rs:9`, `drop_constraint_node.rs:9`).
- `Error::InvalidColumnDefinition` (`crates/kiseri/src/error.rs:81`) replaces the plain thrown errors for `on_delete` without `references` and `stored` without a generating expression.
- `rename_constraint` returns `AlterTableExecutor`: Kysely's return value has an `ifExists` that fails.
- A column or index builder takes an expression through `column_expr`, `as_expr`, and `as_` (a `select` for `create table ... as`), the `_expr` split of D37.

The owner approved these names, beyond the plan's wording, on 2026-12-13: `Error::InvalidColumnDefinition`, `OnModifyForeignAction`, `OnCommitAction`, `DropConstraintModifier`, `column_expr`, `as_expr`, `as_`, `drop_column_with` with `DropColumnBuilder`, `Introspection::get_tables_with`, `TableMetadata.is_foreign`, and `rename_constraint` returning `AlterTableExecutor`. `crates/kiseri/tests/schema.rs` ports 88 of Kysely's 147 `testSql` cases (its module doc lists the 59 skipped), and each builder runs on in-memory SQLite and on Postgres.

Rejected: a schema method on `Kiseri` only (a migration runs inside a transaction); a hand-picked subset of the builders (every gap becomes a raw-SQL workaround in migrations); the callback always (`|col| col` on every plain column).

### D51. DDL nodes, and data types that parse strictly (owner, 2026-12-13)

`RootNode` has the variants `CreateTable`, `AlterTable`, `DropTable`, `CreateIndex`, and `DropIndex` (`crates/kiseri/src/operation_node/root_node.rs:12`), over one struct per node kind (`CreateTableNode`, `ColumnDefinitionNode`, `DataTypeNode`, `DefaultValueNode`, `GeneratedNode`, `ReferencesNode`, the constraint nodes, `AddColumnNode`, `DropColumnNode`, `RenameColumnNode`, `AlterColumnNode`, and the constraint add, drop, and rename nodes). Each has its arm in `OperationNodeTransformer` and `OperationNodeVisitor` and its visit in `DefaultQueryCompiler`, ported from `default-query-compiler.ts`. DDL takes no parameters, so a schema statement compiles with an empty parameter list.

`DataTypeNode::new` (`crates/kiseri/src/operation_node/data_type_node.rs:87`) accepts Kysely's list in `data-type-parser.ts` (`integer`, `text`, `varchar(255)`, `numeric(10, 2)`, `timestamptz`, `jsonb`, `uuid`, the range types, and the rest) and a size only where Kysely allows one; any other text is `Error::InvalidDataType` from `compile()` (D16). Kysely's `parseDataTypeExpression` throws for text outside the list as well; kiseri returns the error from `compile()` instead (D14). A type outside the list is an `Expression` (`sql::raw("int4range")`), which carries `AssertSqlSafe` for dynamic text (D38).

Rejected: any `&str` as raw SQL in a data type (reopens the hole D38 closed).

### D52. Defaults are immediate values; text is `E'...'` on Postgres (owner, 2026-12-13)

A column default and a partial-index condition write their value into the SQL, as in Kysely, since DDL binds nothing. `default_to(impl IntoOperand)` takes the value; text goes through a new compiler hook, `append_string_literal` (`crates/kiseri/src/query_compiler/default_query_compiler.rs:67`), which doubles `'` and is what `sanitize_string_literal` calls (`:61`). The Postgres compiler overrides it to write `E'...'` with `\` and `'` doubled (`crates/kiseri-postgres/src/dialect/postgres_query_compiler.rs:22`), correct whatever `standard_conforming_strings` says, while SQLite has no backslash escapes and keeps `'` doubling. Bytes and a float that is not finite stay `Error::InvalidImmediateValue`. This fires the trigger of `issue-00001` item 3 (the first path that makes a text value immediate), which is now `resolved` (`3567f16`). Both dialects round-trip a text with `'` and `\` through a live `create table ... default` (`crates/kiseri-sqlite/tests/schema.rs`, `crates/kiseri-postgres/tests/schema.rs`).

Rejected: refusing text defaults (the most common default); one escaping for both dialects (wrong on Postgres when `standard_conforming_strings` is off).

### D53. Introspectors: `Dialect::create_introspector` and `db.introspection()` (owner, 2026-12-13; Q4)

`Dialect::create_introspector() -> Arc<dyn DatabaseIntrospector>` is a required method (`crates/kiseri/src/dialect/dialect.rs:26`), and `QueryCreator::introspection()` (`query_creator.rs:67`) returns an `Introspection` that binds it to the creator (`crates/kiseri/src/introspection/mod.rs:108`), so `trx.introspection()` reads through the transaction. `get_schemas`, `get_tables`, and `get_tables_with(DatabaseMetadataOptions)` return Kysely's `SchemaMetadata`, `TableMetadata { name, schema, is_view, is_foreign, columns }`, and `ColumnMetadata { name, data_type, data_type_schema, is_nullable, is_auto_incrementing, has_default_value, comment }`. A `compile_only()` dialect fails with `Error::NoDriver`. The default result leaves out the migrator's table (`DEFAULT_MIGRATION_TABLE`, `migration/mod.rs:21`, public for the same reason; the introspector runs its catalog queries through the public `introspection::query`, which takes `AssertSqlSafe<&'static str>`) and SQLite's `sqlite_` tables unless `with_internal_tables` is set. `DatabaseMetadataOptions::migration_table` names another table to leave out in place of the default (K71); the CLI's only introspection call, in `migration:fresh`, passes its configured name and lists with `with_internal_tables`, so the table is dropped.

Where kiseri differs from Kysely's queries:

- SQLite hides `sqlite_` tables with an escaped underscore; Kysely's `not like 'sqlite_%'` also hides a table such as `sqliteX` (`crates/kiseri-sqlite/src/dialect/sqlite_introspector.rs`).
- Postgres checks `has_schema_privilege` by schema oid and finds an auto-increment column through `pg_depend`, so a schema that another session drops mid-query cannot fail the call; Kysely uses the schema name and `pg_get_serial_sequence`, which resolves the table by name (`crates/kiseri-postgres/src/dialect/postgres_introspector.rs`).
- `TableMetadata.is_foreign` marks a Postgres foreign table (approved, D50).

When this was built the introspector hid only the default migration table name, so a migrator configured with `Migrator::table("x")` showed up in `get_tables` (`issue-00004`); `DatabaseMetadataOptions::migration_table` now names the table to hide (K71). Owner pick Q4: the introspectors stay in this plan, because roadmap Phase 2 names them and Phase 5 (codegen) needs them. Rejected: moving them to Phase 5 (the migrator does not need them).

### D54. Migration locks on the adapter; Postgres polls `pg_try_advisory_lock` (owner, 2026-12-13)

`DialectAdapter` gains `acquire_migration_lock` and `release_migration_lock` (`crates/kiseri/src/dialect/dialect_adapter.rs:29`, `:35`), taking the `QueryCreator` of the connection the migrator holds; the default takes no lock, which is right for SQLite's single connection (D24). `SqliteAdapter::supports_transactional_ddl` is `true` (`crates/kiseri-sqlite/src/dialect/sqlite_adapter.rs:21`): SQLite rolls DDL back, and a Migrator test proves it. Kysely's value is `false` out of caution.

Postgres takes an advisory lock on Kysely's key (`LOCK_KEY`, `crates/kiseri-postgres/src/dialect/postgres_adapter.rs:12`) by polling `pg_try_advisory_lock` and sleeping `select pg_sleep(0.1)` on the server between attempts, for one hour at most (`LOCK_TIMEOUT`, `:15`, measured with `std::time::Instant`). The timeout is `MigrationError::LockTimeout { waited }` (`Error::Migration`), so a caller can match it and retry later or alert; it reports how long the run waited. Kysely's one blocking `pg_advisory_lock` under a `lock_timeout` keeps the waiter's snapshot open for the whole wait, and a holder running `create index concurrently` waits for every older snapshot: each waits for the other and Postgres reports `40P01`. A sleeping statement holds its snapshot for 100 ms at most and waits on no lock, so the cycle cannot form; core needs no timer. The cost is up to 100 ms of latency to take a released lock, and no fairness between waiters. `a_waiting_migrator_does_not_deadlock_create_index_concurrently` (`crates/kiseri-postgres/tests/migration.rs`) fails with `40P01` on the blocking statement and passes on the loop. The sleep selects a boolean from its `void` result, since `kiseri-postgres` cannot decode `void` into a `Value`.

The Postgres migration tests still take turns through a static mutex. With it removed, five trial runs still failed in every run (after `Migrator::status` was fixed, D57): three tests read `pg_locks` for the whole database, time how quickly the lock comes back, or expect to take it first (`a_dropped_run_frees_the_lock_and_rolls_back`, `the_advisory_lock_is_held_during_a_run_and_released_after`, `a_waiting_migrator_does_not_deadlock_create_index_concurrently`), and another test's migrator holds the lock at the wrong moment. Those assertions are about one database, not one schema, so the mutex is the right isolation.

Rejected: a lock table (D24); Kysely's blocking statement (the deadlock above, `issue-00003`); `lock_timeout` plus a retry (the waiter would still hold its snapshot).

### D55. A migration is a value; SQL files split as goose splits them (owner, 2026-12-13)

`Migration` (`crates/kiseri/src/migration/migration.rs:69`) holds a file name, a name, a version, a SHA-256 checksum, a transaction flag, and what it runs: SQL statements or Rust function pointers (`MigrationFn`). `Migration::sql(file, text)` and `Migration::rust(file, source, up)` never fail: a bad file name or SQL file is kept and the `Migrator` returns the error before it runs anything (D14). There is no provider trait: Kysely's `MigrationProvider` has one implementation per source and nothing else varies. Two sources make the list: `read_sql_dir(path)` (`crates/kiseri/src/migration/source.rs:27`, for a binary that reads `.sql` files at run time; other extensions are ignored and an `.rs` file is an error that points at `migrations!`) and `kiseri::migrations!` (D56).

`parse_file_name` (`migration.rs:280`) reads the version from the digits before the first `_` and `sort_and_check` (`migration.rs:311`) sorts numerically and names both files of a duplicate (D11). The marker parser (`crates/kiseri/src/migration/sql_parser.rs:54`, ported from goose's `parser.go`) knows `up`, `down`, `no-transaction`, `statement-begin`, and `statement-end`, each written `-- +kiseri-<name>` (D8); outside a block a statement ends at a line whose last non-comment word ends with `;`. A missing `-- +kiseri-up`, an unclosed block, an unknown marker, or an unfinished statement is `MigrationError::Parse { file, line, message }`. Each statement runs as its own `RootNode::Raw`, since Postgres prepares one statement at a time. File text is trusted developer input and is wrapped in `AssertSqlSafe` at one place (`crates/kiseri/src/migration/migrator.rs:617`).

Where kiseri differs from Kysely: it sorts by numeric version, not `Object.keys().sort()` of the names (`migrator.ts:621`); it reads `.sql` files and fails on an `.rs` file, where Kysely's `FileMigrationProvider` imports JS modules and skips files with no migration export (`file-migration-provider.ts:37-69`); and it identifies a migration by version and checksum, where Kysely keys by name with no content hash (D11, D28).

Rejected: Kysely's `MigrationProvider` trait; a byte-wise sort of names.

### D56. Rust migrations are free functions embedded by `migrations!`; the feature is `macros` (owner, 2026-12-13; Q2)

A Rust migration file defines `pub async fn up(db: &kiseri::QueryCreator) -> kiseri::Result<()>`, optionally `down`, and `pub const TRANSACTION: bool = false;`. `kiseri::migrations!("dir")` (`crates/kiseri-macros/src/migrations.rs:39`) reads the folder at compile time against `CARGO_MANIFEST_DIR` (D32), mounts each `.rs` file with `#[path]` (the generated module allows `unreachable_pub` and `clippy::duplicate_mod`), finds `down` and `TRANSACTION` with `syn`, wraps the functions in boxed futures, and embeds the text with `include_str!`, so the checksum is the file text (D28) and an edit rebuilds the crate. `TRANSACTION` is read through the module so rustc checks its type. A `.sql` file becomes `Migration::sql(name, include_str!(file))`. A bad file name, a duplicate version, and a Rust file without `pub async fn up` are compile errors that name the file (9 unit tests in the macro and 3 `compile_fail` doc tests over `crates/kiseri/tests/fixtures`). The checksum is computed at run time in `kiseri` with `sha2`, so `kiseri-macros` gains no dependency beyond `syn`'s `full` feature.

A file added to the folder is not seen until the crate rebuilds for another reason: `proc_macro::tracked::path` is still unstable on Rust 1.100 (E0658, rust-lang/rust#99515), while an edit to an existing file rebuilds through `include_str!`. The user's `build.rs` carries `println!("cargo:rerun-if-changed=migrations");`, and the macro's rustdoc and the docsite say so. The fixture `crates/kiseri-sqlite/tests/migrations` (one SQL, one Rust without `down`, one with `TRANSACTION = false`) runs through the Migrator in `crates/kiseri-sqlite/tests/migrations_macro.rs`; it lives in the driver crate because `kiseri` takes no driver dependency.

Owner pick Q2: the `derive` feature is renamed `macros`, covering `#[derive(FromRow)]` and `migrations!` (sqlx's split), with no alias since nothing is released; the Migrator and `sha2` compile always, as Kysely ships its migrator in core. Where kiseri differs from Kysely: it embeds the folder at compile time, because a Rust binary cannot load code at run time (D8).

Rejected: a `Migration` trait users implement (boxed futures in user code); keeping `derive` and adding a `migrations` feature; gating the Migrator and `sha2` behind `migrate`.

### D57. The Migrator: one pinned connection, a transaction per migration (owner, 2026-12-13)

`Migrator::new(&db, migrations)` (`crates/kiseri/src/migration/migrator.rs:120`) takes the instance and any `IntoIterator<Item = Migration>`; the setters are `table`, `allow_unordered`, `ignore_checksum`, `on_migrating`, `on_migrated`, and `on_failed` (D33; hooks are synchronous `Fn + Send + Sync`). Operations: `migrate_to_latest`, `migrate_up`, `migrate_down(n)`, `migrate_to(name)`, `rollback_batch`, `reset`, `status` (D25). A run (`run`, `migrator.rs:260`) pins one connection with the `KillSession` cancel strategy (`pin`, `:250`), takes the adapter's lock on it, creates the table with `create table if not exists` through the schema builder (`ensure_table`, `:299`), validates before it touches anything (`plan`, `:373`: missing, checksum, out of order, irreversible), then runs each migration and inserts its row (`executed_at` from the database's `current_timestamp`, `execution_time_ms` from `Instant`) in one transaction when the adapter allows it and the migration does not opt out (`run_step`, D26). The table is D24's. The `HeldLock` guard (`:106`) kills the session when a run is dropped between taking and releasing the lock, so a session lock never returns to the pool; with `CancelQuery` instead the next run hangs (mutation-checked).

Where kiseri differs from Kysely:

- One transaction per migration, with its row inside, where Kysely wraps the run in one when DDL is transactional (`migrator.ts:574-580`): one `create index concurrently` would turn transactions off for all (D26).
- It sorts by numeric version and runs applied migrations in `(batch, version)` order, so no clock enters the order and Kysely's clock-skew code (`migrator.ts:621-683`, `837-851`) has no counterpart.
- It takes the lock first and creates the one table inside it, so no race handling is needed; Kysely creates both tables before the lock and tolerates the race (`migrator.ts:394-474`).
- `Migrator` takes `&Kiseri` and always pins a connection of its own, so it cannot join a caller's transaction (Kysely can, `migrator.ts:558-572`): the per-migration transaction and the session lock need a connection of their own.
- `reset()`, `migrate_down(n)`, and `rollback_batch()` replace `migrateTo(NO_MIGRATIONS)` and the one-step `migrateDown` (`migrator.ts:203-315`).
- `executed_at` is the database's `current_timestamp`, stored in a `timestamp` column (Postgres converts it in the session time zone), where Kysely stores an ISO string from the client clock (`migrator.ts:796-803`): the database clock is the single authority across machines.
- Hooks exist; Kysely has none (D33).
- `status()` finds the migration table where `ensure_table` creates it. A name without a schema is looked up in the connection's current schema (`current_schema()` on Postgres, the only schema on SQLite), where Kysely's `#doesTableExist` accepts a table of that name in any schema and then reads it unqualified, which finds another schema's table or fails with `42P01`. A decoy `kiseri_migration` in another schema is ignored (`status_ignores_a_same_named_table_in_another_schema`, `crates/kiseri-postgres/tests/migration.rs`). `Migrator::table("schema.name")` looks in that schema.

Rejected: one transaction for the whole run (D26); Kysely's lock table (D24); a Migrator that joins the caller's transaction (it could not hold its lock and its connection for the run).

### D58. Migration results return through `Result`; a rollback without `down` fails first (owner, 2026-12-13; Q3)

Every operation returns `Result<Vec<MigrationResult>>` (`name`, `direction`, `batch`, `duration`; `crates/kiseri/src/migration/results.rs:37`). Failures are `Error::Migration(Arc<MigrationError>)` (`crates/kiseri/src/error.rs:87`), an enum (`crates/kiseri/src/migration/error.rs:16`): `Failed { migration, direction, cause, completed }` (the results before the failure), `ChecksumMismatch`, `OutOfOrder`, `Missing`, `DuplicateVersion`, `InvalidName`, `Irreversible`, `NotFound`, `Parse`, `LockTimeout`, and `Io`. `status()` returns `Vec<MigrationStatus>` with a `MigrationState` of `Applied`, `Pending`, `Changed`, or `Missing`, the batch, and the time (`results.rs:68`); it reads only, creates no table, and takes no lock. Kysely returns `MigrationResultSet { error, results }` and never throws (`migrator.ts:317-338`), and its failed migration is listed as `Error` with the rest `NotExecuted`; a Rust caller wants `?`, and `Failed` carries what finished.

Owner pick Q3: rolling back a migration without `down` fails validation with `MigrationError::Irreversible`, naming it, before anything runs, so a batch never half rolls back. Kysely skips such a migration and keeps its row (`migrator.ts:739-754`), which breaks D25's batch.

Rejected: Kysely's result shape (an `Ok` that holds an error); the skip that keeps the row.

### D59. The CLI resolves a `Context` from `kiseri.toml`, a `.env`, and the database URL (owner, 2026-12-14; Q1)

`kiseri-cli` is a library (`kiseri_cli`) and the `kiseri` binary, whose `main` calls `kiseri_cli::main()` (`crates/kiseri-cli/src/lib.rs`). `Cli` is `GlobalArgs` (`-c, --config`, `-C`, `--database-url`, all `global`) plus a `Command`; the migration, seed, and database groups are separate enums that carry their colon names (`#[command(name = "migration:run")]`), so a user flattens the ones they want. `Context::resolve(&GlobalArgs)` (`context.rs`) does D32's discovery: `-C` moves the working directory (canonicalized), `-c` names the file relative to it, otherwise the nearest `kiseri.toml` at or above it; every relative path (`dir`, a SQLite file) resolves against the config's directory, or the working directory without a config. `kiseri.toml` has `deny_unknown_fields` at every level, and a parse error carries the line and the kind of the message (cut before the parser's first quote, since it quotes the offending value), never the source line or a value, which could be the URL. The `.env` is read only beside the config (or in the working directory without one), by kiseri's own parser (`dotenv.rs`): `KEY=VALUE`, an `export` prefix, own-line `#` comments, single quotes literal, double quotes with `\n`, `\"`, `\\`, an unquoted value to the end of the line (a `#` stays), an error with the line number and never a value for a malformed line. `${NAME}` in a config string reads the process environment, then the `.env`; an unset name is an error naming it, a lone `$` stays, and `database_url` expands only when no flag overrides it, so an unset variable there does not block `migration:create`. The URL is the first of the flag, `database_url`, `DATABASE_URL` in the process environment, `DATABASE_URL` in the `.env`. `init` and `completions` use a context that reads no config, so a broken file above the directory cannot block them (`Context::bare`).

The scheme picks the driver (`url.rs`): `postgres://` and `postgresql://` open `PostgresDriver::connect`, `sqlite:<path>`, `sqlite://<path>`, and `sqlite::memory:` open `SqliteDriver`; anything else is an error that lists the schemes and shows the URL only through `mask_url` (the userinfo ends at the last `@`, so a password holding `/`, `?`, `#`, or `@` is hidden whole, as is every `password=` query value, whose key may be percent-encoded; text that is not a `://` URL is never echoed). Each driver is a Cargo feature, `postgres` and `sqlite`, on by default (owner pick Q1); `Context::connect` fails naming the feature when the driver is compiled out. `CliError` prints as `error: <message>` with its source chain; exit codes are 0, 1 for a failed command, and 2 for clap's usage errors.

Where this differs from kysely-ctl: K55 and K56.

Rejected: both drivers always compiled in (every embedder would build `tokio-postgres` and its pool); `dotenvy` and the `config` crates (D30); reading `.env` files up the tree (D32: the one beside the config wins); expanding `${VAR}` only in `database_url` (D30 says values).

### D60. The `migration:` commands run the core `Migrator` and print its hooks (owner, 2026-12-14; P5, P6, P8, P10)

`kiseri-cli/src/migration/` holds no migration logic: `run`, `rollback`, `reset`, and `status` read the folder with `read_sql_dir` (before the database opens, so a bad file fails without connecting), build a `Migrator` from the context (`table`, `allow_unordered` OR-ed with the flag, `--ignore-checksum` on `run`, `rollback`, and `reset`; `status` only reports a changed file) and call `migrate_to_latest`, `rollback_batch`, `migrate_down(n)` (`--step`), `migrate_to(name)` (`--to`; `Migrator::migrate_to` also goes up, so the CLI reads `status()` first and fails with exit 1, before anything runs, when the target is pending: a rollback never applies a migration; a name that is neither applied nor pending is the migrator's `NotFound`), `reset`, and `status`. Output is one stdout line per migration from the `on_migrated` hook (`migrated  <name>  (<n> ms)`, `rolled back  <name>  (<n> ms)`), `nothing to migrate` or `nothing to roll back` for an empty run, and a table for `status`; a failure is the `error:` line of D59 with exit code 1, after the lines of the migrations that finished. `--seed` runs the seeds after the migrations (D64).

`migration:create` validates the name (`[a-z0-9_]`, at most 200 bytes), makes the folder, and numbers the file: the next sequence is the highest version below `10^13` plus one (a gap is not filled, a 14-digit timestamp never counts), `--timestamp` or `naming = "timestamp"` writes `YYYYMMDDHHMMSS` in UTC and fails when a file already has that version. The template comes from the name: `create_<table>_table` creates the table, `add_<column>_to_<table>` and `<column>_to_<table>` alter it (the last `_to_` splits, so a column may contain one), anything else is empty. `--rust` writes `up` and `down` functions for `kiseri::migrations!`. The file is opened with `create_new`, so nothing is overwritten.

`migration:fix` takes the timestamp-versioned files, in timestamp order, and renames them to the next free sequence numbers after the highest sequential version, as goose's `fix` does; it fails before renaming when a target exists. It then reads the migration table through `Migrator::status` with no migrations (every row comes back as a missing file) and warns for each renamed file whose old name the table records: its row keeps the old name, so the next run would report it missing. It never creates a SQLite file and never fails on an unreadable table.

The guard (`guard.rs`) is D31 as built: `PostgresAddress` reads the URL the way `tokio-postgres` does, because that parser connects: the credentials end at the first `@` anywhere in the text, every `host=` parameter (the key may be percent-encoded) adds a host to the authority's, `hostaddr=` is the address actually dialed, and `dbname=` and `user=` override the path. It never keeps the password. A URL is local only when it is readable (no `@` after the credentials, no malformed host or parameter), every host is `localhost`, an address of `127.0.0.0/8`, `::1`, or a socket directory (an empty host list counts), and every `hostaddr` is a loopback address; a SQLite file and `sqlite::memory:` are local. Anything else, including a URL read differently from the driver, is remote and prints no host from the unreadable text, since it may hold a piece of the password. A remote database without `--force` prints the host and database on stderr and reads the database name from stdin when stdin is a terminal (`std::io::IsTerminal`), and fails before connecting otherwise.

Where this differs from kysely-ctl: K57 to K61.

Rejected: a `--step` or `--to` on `migration:reset` (it is all of them; `rollback --to` covers the rest); a one-step `migration:up` (`migration:run` applies everything pending, and `Migrator::migrate_up` stays a library call); printing from a result list after the run (a failure would show nothing of what had finished).

### D61. Rust migrations run through the `[migrations] runner`; `kiseri_cli::run` is the other end (owner, 2026-12-14; P7)

`runner::needed` (`crates/kiseri-cli/src/runner.rs`) is true for `migration:run`, `rollback`, `reset`, `fresh`, and `status`, and for `database:reset`, when the migrations folder holds any file ending in `.rs` (the rule `read_sql_dir` uses to reject the folder); `migration:create` and `fix` only touch files and never delegate. `Context` splits `runner` into words when the config loads (an unclosed quote is a config error for every command, since the words are expanded there), then expands `${VAR}` inside each word, so an environment value with spaces stays one word. `delegate` prints `running <program and arguments>` to stderr with the password of any database URL in a word hidden (`mask_url`), starts the program in the config directory (so a relative program path and the runner's own `kiseri.toml` lookup match this run's), appends the command line, and returns the child's exit code. The split is the shell's quoting without a shell (`split`): whitespace separates words, single quotes are literal, double quotes keep everything but `\"` and `\\`, a backslash outside quotes takes the next character, and nothing is expanded by the split itself. The command line is this process's arguments with `-c`, `-C`, and `--config` removed and `-c <absolute config file>` put in front: the runner starts in the config directory, where a relative `-C` or `-c` would point elsewhere. The child gets `KISERI_RUNNER_ACTIVE=1`, and a run that sees it set refuses to delegate again, so `runner = "kiseri"` fails with a message instead of starting processes without end. Without `runner` the command fails and names `runner` under `[migrations]`; a program that cannot start is an `Io` error naming it; a child killed by a signal is `CliError::Runner`.

`kiseri_cli::run(Vec<Migration>) -> ExitCode` parses the same `Cli` and runs the command with the embedded list in place of `read_sql_dir` (`Source::Embedded`), never delegating; `main` is `Source::Folder` with delegation on. `execute` stays the folder form for an embedder's own CLI. The CLI tests use `examples/cli-migrate-runner` (binary `migrate`), a binary that calls `run` with `Migration::rust` entries, as the runner; the test builds it with `cargo build -p example-cli-migrate-runner --bin migrate` and asks cargo for the path, because the package is not a dependency of `kiseri-cli`, so a test run does not build it.

Where this differs from kysely-ctl: K62.

Rejected: passing the raw command line unchanged (a relative `-C` breaks in the runner's directory); a shell (`sh -c`) to run the runner (quoting and portability become the user's problem, and `${VAR}` already covers the environment); delegating only for `.rs` files whose names parse as migrations (the binary would then run the SQL files of a mixed folder and skip the Rust ones; any `.rs` file counts, as in `read_sql_dir`); `execve` instead of waiting (no Windows form).

### D62. `database:` commands and `migration:fresh` run DDL through a `Session` (owner, 2026-12-14; P9, Q4)

The schema builders have no `create database`, `drop view`, or `pragma`, and `Kiseri` has no public raw-execution method, so the CLI's `Session` (`crates/kiseri-cli/src/session.rs`) keeps the driver and compiler of the dialect it built the `Kiseri` from (`Dialect::create_driver`, `create_query_compiler`) and runs a statement as a `RawNode`: a fixed `&'static str` followed by nodes, where every name is an `IdentifierNode` or `TableNode` that the dialect's compiler quotes (`"` doubled) and the only other text is a literal word such as cascade. No name is ever put into SQL text by the CLI. `Context::open` returns the `Session`; `connect` is its `Kiseri`.

Postgres `database:create` and `drop` connect to the `postgres` database of the same server: `maintenance_url` replaces the path and drops a `dbname` parameter and keeps the rest of the URL as written, so the password is never parsed or printed. The name is `PostgresAddress::database` (the `dbname` parameter, the path, else the user, as libpq). `create database <name>` fails with the server's error when it exists; `drop database if exists <name>` does not, and dropping `postgres` itself is refused before connecting. SQLite `create` makes the file with `create_new` (and its folders) and fails when it exists; `drop` first reads the file's first 16 bytes and refuses a file that is not `SQLite format 3\0` (an empty file, which `create` writes, passes, and a missing file is `nothing to drop`), so a wrong `sqlite:` path never deletes another file, then removes the file and its `-wal`, `-shm`, and `-journal`. `sqlite::memory:` is refused for both: it lives inside one process. `database:reset` is drop, create, and `migration:run` over the same source, so Rust migrations go through the runner as the other commands do.

`migration:fresh` (owner pick Q4) reads the migration files first, so a bad folder fails before anything is dropped, then asks the guard, then lists the tables and views with `DatabaseMetadataOptions { with_internal_tables: true }` (the listing includes the migration table, whatever its name, so it is dropped in any case) and drops the views, then the tables, each `if exists` with a line `dropped  <name>`. On Postgres only objects in `current_schema()` count, each is schema-qualified and dropped with `cascade` (a foreign table with `drop foreign table`); on SQLite `foreign_keys` is read, turned off for the drops, and set back, because `drop table` on a parent with child rows fails with it on. A migration table in another schema (`audit.kiseri_migration`) is dropped explicitly. Types, sequences, functions, other schemas, and a materialized view that depends on no dropped table stay (the introspector lists tables and views only; a dependent materialized view goes with its table through `cascade`). The migrations then run on the same session. `--seed` runs the seeds after the migrations (D64); they are read first, so a bad seed fails before anything is dropped.

Where this differs from kysely-ctl: K63 and K64.

Rejected: a public raw-execution method on `Kiseri` (a new public API for two commands; `Session` stays inside the CLI); dropping and recreating the schema or the SQLite file for `fresh` (needs schema ownership, loses grants; the owner's pick Q4); `drop database ... with (force)` (it ends other people's sessions; the user can end them or pass nothing and read the server's message); connecting to `template1` for maintenance (the plan names `postgres`).

### D63. `kiseri sql` runs one statement through a `Session` and prints it as text or JSON (owner, 2026-12-14; Q3)

The query text goes to the database as written, inside a raw node marked `AssertSqlSafe`: it is the argument the user typed on their own command line, as with `psql -c`, so it carries no parameters and nothing in it is assembled from other input (`crates/kiseri-cli/src/sql.rs`). The statement runs on the `Session` of D62, so a SQLite file or a Postgres server is reached the way every other command reaches it, with no guard: `sql` can run any statement, and a local or remote database is the user's to choose.

A result with rows prints as a text table: the column names, a rule of dashes, one line per row, and `(N rows)`. Each column is padded to its widest cell (counted in characters) and separated by two spaces; the last is not padded. A line break, carriage return, or tab in a cell or a column name shows as `\n`, `\r`, `\t` so a row stays one line, and every other `char::is_control` character and the bidirectional overrides (U+202A to U+202E, U+2066 to U+2069) show as `\u{1b}` and the like, so a value read from a database cannot move the cursor or recolor the terminal. Cells: `NULL`, `true` and `false`, integers, floats in Rust's `Debug` form (`1.0`, so a real stays recognisable), text as is, and a blob as `\x` and lowercase hex, the form Postgres prints a `bytea` in. A `numeric` column is the exact decimal text the Postgres driver decodes. A `date`, `time`, and `timestamp` print as ISO 8601 (`2026-12-14`, `05:30:00`, `2026-12-14T05:30:00`), a `timestamptz` as RFC 3339 in UTC (`2026-12-14T05:30:00Z`), a `uuid` hyphenated, and a `json` or `jsonb` document as compact JSON with its keys sorted (`serde_json` without `preserve_order`; `jsonb` sorts them anyway). Without rows, a statement the driver counted prints `N rows affected` (`1 row affected` for one) and any other (a `select` that matched nothing) prints `(0 rows)`; the result carries no column names when it has no rows, so an empty table has no header.

`--json` prints one line: an array with one object per row, keys in column order. `serde_json` escapes the strings and writes the numbers, but the objects are joined by hand, because its map type sorts keys alphabetically and would merge a column name that repeats (`select 1 as n, 2 as n`); here both stay. A float that is NaN or infinite becomes `null`, the way `serde_json` writes it; a blob is the `\x` hex string. A date, time, instant, or UUID is a string, and a JSON document is a nested value, not a string holding JSON. When the statement returned no rows, stdout is `[]` so a script can always parse it, and the affected count goes to stderr as `N rows affected`.

A failure is the `error:` line of D59 with exit code 1, carrying the database's own message (`near "selct": syntax error`). The CLI turns on the `json`, `uuid`, and `jiff` features of `kiseri` and `kiseri-postgres` in its own `Cargo.toml` (no Cargo feature of `kiseri-cli` of the same name), so those Postgres columns decode; a column type with no `Value` still fails with the driver's message, and a cast (`::text`) is the way around it. SQLite has no such types: it returns a date or UUID column as the text or blob stored in it, so `kiseri-sqlite`'s features, which only bind parameters, stay off.

Where this differs from kysely-ctl: K65.

Rejected: building the objects with `serde_json::Map` (loses column order and repeated names); the `preserve_order` feature of `serde_json` (a new transitive dependency, and still merges repeated names); printing the count in the JSON array itself (the output stops being an array of rows); asking the guard before a write (the command cannot tell a `select` from a `drop` without parsing SQL).

### D64. Seeds are SQL files split by the core parser and run in one transaction each (owner, 2026-12-14; P11, Q2)

`kiseri::migration::split_statements(text)` (`crates/kiseri/src/migration/sql_parser.rs`) is the one public addition: it splits a script with the parser a migration's up section uses, starting inside that section, so a seed needs no markers and `-- +kiseri-statement-begin` and `-- +kiseri-statement-end` keep a function or trigger body whole. The `-- +kiseri-up`, `-- +kiseri-down`, and `-- +kiseri-no-transaction` markers fail with the line they are on (a script has no sections, and the caller decides about the transaction); an empty text has no statements. The error carries an empty file name, and the CLI adds the path. Rejected: a method that returns the statements of a `Migration` (the seed would need a file name with a version and a `-- +kiseri-up` marker prepended, which shifts every line number), a second splitter in the CLI (two parsers drift apart), and running seeds through a `Migrator` with a throwaway table (it creates and drops tables and fires the migration hooks).

`seed:create <name>` writes `<name>.sql` in `[seeds] dir` (snake case as for a migration, no version prefix, never overwrites, creates the folder) with two comment lines. `seed:run` reads the folder (`crates/kiseri-cli/src/seed.rs`): files ending `.sql` are seeds, sorted by file name; a file ending `.rs` is an error that names the file and says Rust seeds are not supported, even when `--only` names another seed (owner pick Q2); other files and names starting with `.` are left alone. Every seed is read and split before the first one runs, so a seed that does not parse (the error names the file and line) or a Rust file stops the command with nothing changed. `--only <name>` takes the file name without `.sql` (with it too) and fails when no seed has that name. A missing folder is an error naming it.

Each seed runs through `Session::run_in_transaction`: the statements compile first, then the connection begins a transaction, runs them in order, and commits; the first failing statement rolls the seed back, the error is the statement's own (exit 1, `error:` on stderr, preceded by `failed  <name>  (rolled back)` on stderr), and later seeds do not run. Seeds before the failing one stay committed. Stdout has one line per seed, `seeded  <name>  (<n> ms)`, or `no seeds to run` for an empty folder. Nothing records that a seed ran (D29), and `seed:` commands never go to the runner of D61: SQL needs no user binary.

`migration:run --seed` and `migration:fresh --seed` load the seeds first, run the migrations, then run the seeds on a connection of their own; a seed problem fails before the migrations change anything, and `fresh` before it drops anything. A migration that fails means no seed runs. The guard is not asked for `seed:run`: it adds rows and the command's own SQL decides what else happens.

`CliError::NotImplemented` is gone, since no command returns it any more (the project keeps no placeholder for a shape it replaced).

Where this differs from kysely-ctl: K66 and K67.

Rejected: `.rs` seeds and a `kiseri::seeds!` macro (owner pick Q2: new public surface with no user yet; roadmap entry RI-6); recording applied seeds in a table (D29); one transaction for every seed (a late failure would discard seeds that were fine).

### D65. Each dialect lives in its driver crate, and the driver is a default feature of it (owner, 2026-12-14; plan-00006 P1 to P4, Q1, Q2)

The compiler, adapter, introspector, and `Dialect` of a database sit in the crate of its driver, under `src/dialect/`, and the crate exports them at its root beside the driver: `SqliteDialect`, `SqliteQueryCompiler`, `SqliteAdapter`, `SqliteIntrospector` from `kiseri-sqlite` (`use kiseri_sqlite::{SqliteDialect, SqliteDriver};`), and the four `Postgres` types, with the advisory lock in `PostgresAdapter`, from `kiseri-postgres`. `kiseri::dialect` keeps the `Dialect` and `DialectAdapter` traits, and `kiseri` keeps `DefaultQueryCompiler`; the core names no SQLite type and holds no alias for the old path (no backward compatibility). This reverses D7, whose reason (Turso and libSQL share the SQLite compiler) is met another way: those crates will depend on `kiseri-sqlite` with `default-features = false`. The rule that a driver crate never depends on another now reads "never on another's driver": the dependency is on the dialect alone and pulls in no driver.

The driver is the default feature `driver` of its crate: `rusqlite` and `futures-core` are optional dependencies behind it in `kiseri-sqlite`, and `tokio-postgres`, `deadpool`, `tokio` (its I/O traits and `sync`), and `futures-core` in `kiseri-postgres`; the driver modules (for SQLite the worker, channels, and error mapping too) compile only with it. `cargo tree -p kiseri-sqlite --no-default-features` shows no `rusqlite`, so a compile-only user or a driver for another SQLite-family database does not build the bundled C library, and the same for Postgres shows no `tokio-postgres` or `deadpool`. The `json`, `uuid`, and `jiff` features forward to `kiseri` with or without `driver`; the Postgres ones reach the native `tokio-postgres` types through the weak form (`tokio-postgres?/with-uuid-1`), which turns the dependency on only with `driver`. `kiseri-cli`'s `sqlite` and `postgres` features turn the driver features on.

The core makes three items public that a dialect outside it needs, and nothing more: `driver::NoDriver` (what `compile_only()` is built on), `migration::DEFAULT_MIGRATION_TABLE` (the table name an introspector hides), and `introspection::query(db, AssertSqlSafe<&'static str>, Vec<Value>)`, which runs a dialect's own fixed statement (a catalog query, an advisory-lock call) with its values bound. The text arrives as a `'static` string through `AssertSqlSafe`, the seal every raw path uses, so the statements of the dialects became literals (`concat!` over a macro per variant; the text is unchanged). A third-party dialect crate, a MySQL one for example, can be written with the same public items.

The SQL snapshot tests stay in the core, side by side per dialect as Kysely's `testSql` does. `kiseri` takes `kiseri-sqlite` and `kiseri-postgres` as path-only dev-dependencies with `default-features = false` (no `version`, so `cargo publish` drops them and the cycle never reaches the registry). A `#[cfg(test)]` unit test in `kiseri` cannot use them, because the dev-dependency cycle links a second copy of `kiseri` into unit tests; a test of dialect SQL lives in `crates/kiseri/tests/` (`query_builder.rs`, `query_compiler.rs`, `ddl_compiler.rs`, `kiseri_instance.rs`, `migrator_compile_only.rs`), and rustdoc examples in the core may use the dialect crates, since doc tests link the normal library.

Where this differs from Kysely: K68.

Rejected: re-exporting the core types from the driver crates (the core would still name two databases); a `kiseri-sqlite-core` crate per dialect (a crate more per database, and the default feature makes it unnecessary); no feature gate (every compile-only user and every SQLite-family driver would build the C library); `rusqlite` as the feature name (a different name per crate); an executable raw builder (`sql::raw(..).execute(&db)`) as the statement runner (new builder API larger than this move needs).

### D66. One behavior suite runs against every driver, and a difference between drivers is a field of its `Profile` (owner, 2026-12-14; plan-00005 P1 to P5, Q1, Q2)

Driver behavior is written once, as cases, and run against each driver; the driver crates no longer hold their own copies. The suite is the workspace crate `kiseri-conformance` (`crates/kiseri-conformance`, `publish = false`, a dev-dependency of `kiseri-sqlite` and `kiseri-postgres`; it depends on `kiseri` only, so it names no dialect and adds no cycle). The suite adds no difference from Kysely: Kysely runs one test file over every dialect (`DIALECTS`, `test/node/src/test-setup.ts:109` at the pinned commit) and branches where behavior differs, and the suite keeps that shape with the branch in a `Profile` field instead of an `if` in the case. The one gap it found, a Postgres stream that dropped a write's count, was fixed in the driver (K69, `issue-00005`), so the case asserts one behavior.

- **The harness (P1).** A case is an `async fn(&Fixture)` in `cases.rs` or `cases/{transaction,stream,schema,introspect,migration}.rs`: 87 in all, plus three (`json_round_trips`, `uuid_round_trips`, `dates_and_timestamps_round_trip`) generated only when the driver crate's feature of that name is on. A driver implements `Harness` in its `tests/conformance.rs`: `profile()`, `block_on` (SQLite: the parked-thread poller, no runtime; Postgres: a current-thread tokio runtime), and `seeded()`, a fresh database holding the shared seed (SQLite: in memory; Postgres: a schema per case, dropped when the `Fixture`'s guard drops) with one connection or a pool of two. `conformance_tests!` generates one `#[test]` per case, in a `conformance` module, so a failure names its case and nextest runs the cases in parallel. Rejected: one `#[test]` that loops over every case (the first failure hides the rest); a `Box<dyn Fn>` registry (loses the test names); a `conformance` module in `kiseri` behind a feature (test helpers become published API); files shared with `#[path]` (a driver crate's packaged tests stop building); publishing the crate (Q2: the harness changes while Turso and libSQL are written; it is published when a driver outside this repository needs it).
- **One seed (P2).** `house`, `wizard`, and `spell` have the same columns and rows on every driver, written as each dialect's DDL text in `seed.rs` (`seed::SQLITE`, `seed::POSTGRES`; an empty `artifact` table has a column per value type). Cases read it through the builders and never name a dialect. The migrator cases make their own tables (`owl`, `broom`, `cauldron`), since the seed owns the other names.
- **The profile (P3).** `Profile` (`crates/kiseri-conformance/src/harness.rs`) holds each intended difference between drivers; a case asserts the behavior the field names and a driver that differs says how, so no case is skipped or branches on a driver name. Every field sits next to the record it restates:

| Field | Restates | SQLite | Postgres |
| --- | --- | --- | --- |
| `reports_insert_id` | D45, D46: counts follow Kysely's `SqliteDriver`; Kysely's `PostgresDriver` reports no id | true | false |
| `native_value_types` | D43: storage of `json`, `uuid`, and dates is the driver's | false | true |
| `unique_violation_code`, `primary_key_violation_code`, `missing_table_code` | D45, D46, D21: `DatabaseError::code` is the extended result code or the SQLSTATE | `2067`, `1555`, `1` | `23505`, `23505`, `42P01` |
| `single_connection` | D6, K20: the outer `db` inside a transaction | true | false |
| `transaction_settings` | D47: isolation level and access mode reach the database; Kysely's SQLite dialect ignores them too | false | true |
| `aborts_after_error` | D47, K23: a failed statement aborts a Postgres transaction | false | true |
| `endless_number`, `slow_number` | none: dialect text for a scalar subquery that never returns, and one that returns after a moment, used by the cancellation cases | recursive CTE | `pg_sleep` |

A field with no record is a new difference and gets a K-row in the change that adds it; the last two fields are SQL text, not behavior. What the suite does not assert stays in the driver tests: the type names a schema reports, a primary key's nullability, the server's `pg_stat_activity`, and `cancels_on_server` is not a field, because the shared cancellation cases assert only that the connection comes back.

- **The deletion rule (P4).** A driver test is deleted when its case lands; what stays is what only one driver can show. SQLite keeps 22 tests (the worker and acquire timeouts, an `on conflict rollback` ending a transaction, the type names of its introspector and migration table, the `migrations!` macro's output, SQLite's own error text). Postgres keeps 32 (the pool, the connection block's pool accounting, what the server sees of a cancelled or killed query, the advisory lock, `create index concurrently`, server types and error fields, Postgres-only DDL, and the introspector's schema names and exact types). Both started at 102 and 63.
- **A gap a case exposes (P5).** A fix of a few lines lands as its own `fix` commit with the case as its test; a larger one goes to `issues/` and the case asserts the current behavior, never `#[ignore]`. The suite found one: the Postgres stream yielded no chunk for a statement without rows, so its count was lost (`issue-00005`); the owner chose to make Postgres stream the count as SQLite does, and the fix landed as its own `fix` commit with the case as its test (`crates/kiseri-postgres/src/driver.rs`, `State::Rows` and the portal path), so the case asserts one behavior and the `Profile` has no field for it. No product code changed for the other 88 cases.

### D67. The Postgres driver takes its async runtime from a `Runtime` trait, and a builder replaces `from_pool` (owner, 2026-12-14 and 2026-12-15; plan-00008 P1 to P7, Q1 to Q6)

Supersedes the Postgres and runtime clauses of D2 ("requires tokio: every maintained Postgres pool does") and the pool, `connect`, and `from_pool` clauses of D46. `kiseri-postgres` no longer needs a tokio runtime: every runtime service it uses comes from a `Runtime` value the user picks. `kiseri`, `kiseri-sqlite`, and `kiseri-postgres` are now runtime-agnostic; `kiseri-cli` stays on tokio (D2's CLI clause stands). The difference from Kysely is K73.

- **The trait (P1, Q1).** `Runtime` (`crates/kiseri-postgres/src/runtime/mod.rs`) is public, object safe, and held as `Arc<dyn Runtime>`. Its four methods are `spawn(BoxFuture<'static, ()>)`, `sleep(Duration) -> BoxFuture<'static, ()>`, `connect_tcp(host, port, &TcpOptions)` (the options are D68's), and `connect_unix(path)` (an `Unsupported` error where the platform has no Unix sockets). `Socket` is a boxed stream that speaks tokio's `AsyncRead` and `AsyncWrite`, the traits `tokio-postgres` and the TLS connectors are written against, and records the peer address so a later cancel request goes to the server that answered. A runtime that drops a spawned task is safe: the connection's holder closes the client (P5 below).
- **Two implementations (P2).** `TokioRuntime`, behind the default feature `runtime-tokio`, captures the tokio `Handle` that is current when it is built, so a cleanup after a drop outside the runtime still spawns, and sets `nodelay` and the options of D68. `SmolRuntime`, behind `runtime-smol`, runs on `async-io` and `async-net` (approved as Q1) and gives each spawned task a thread of its own, driven by `async_io::block_on`: no executor crate, and no `futures-io` either, since its socket adapter polls readiness through `Async` and the standard library's `Read` and `Write`. The features are additive; `connect(url)` exists only under `runtime-tokio`, and a build with neither needs `.runtime(...)`. With the defaults off and without `tls`, `cargo tree -e features` shows `tokio` with `io-util` and `sync` only: no `rt`, `net`, or `time`.
- **The pool (P3, Q2).** `deadpool`'s core (no runtime) with kiseri's own `Manager` in `pool.rs`: it resolves the hosts in order (ports, `hostaddr`, `load_balance_hosts`, `target_session_attrs` as `tokio-postgres` pairs them), connects through the runtime, races `connect_timeout` against `Runtime::sleep`, calls `Config::connect_raw`, and spawns the `Connection` future through `Runtime::spawn`. The wait timeout races `Pool::get` against `Runtime::sleep`, so `deadpool-runtime`'s enum is not used. `recycle` first only checked `is_closed`, as `deadpool-postgres`'s fast method did; D68 adds a health check of a connection that sat idle. `deadpool-postgres` and its statement cache are gone (D68 adds a bounded one).
- **The builder (P4, Q3, Q5, Q6).** `PostgresDriver::builder(url)` returns `PostgresDriverBuilder` (`runtime`, `max_size`, `wait_timeout`, `connect_timeout`, `tls`, `build`); `connect(url)` is `builder(url).runtime(TokioRuntime::new()).build()`. `build` returns `Error::Driver`, never a panic, for a bad URL, a missing runtime, or a zero `max_size`. `from_pool` is removed with no shim, and `Manager`, `Pool`, `PooledClient`, and `ConnectError` are private, so no third-party pool type is part of the API. `tls(connector)` sits behind the `tls` feature (off by default): the connector trait `MakeTlsConnect` is behind `tokio-postgres`'s `runtime` feature, so the feature turns that on and a build without it keeps tokio to `io-util` and `sync`; any `C: MakeTlsConnect<Socket>` fits, as `postgres-native-tls` and `tokio-postgres-rustls` do. A private `Connect` trait holds the connector, so the one place where `Socket` meets its types is a single impl. The connector is asked for the `host` of the settings, not the `hostaddr` (a certificate is checked against the name), and it secures the fallback cancel request too. `sslmode=prefer`, the default, goes on in the clear when the server answers "no"; the docs tell users to set `require`. A live TLS handshake is not tested: the test container has no TLS server. `wait_timeout` and `connect_timeout` are a bounded `Duration` with a 5 s default, and an unbounded wait is rejected (Q6): a stuck pool fails its callers instead of hanging them.
- **A deadline for cleanup (P5, Q4).** `spawn_cleanup` races the whole cleanup task (`settle`, `abort`) against a 30 s `CLEANUP_DEADLINE` (500 ms under `cfg(test)`) through `Runtime::sleep` on the stored runtime. On expiry the task is dropped and the holder closes the client, so a stalled connection never returns to the pool. `spawn_cleanup` uses the stored runtime, not `Handle::try_current`. A TCP proxy that stops forwarding stalls the connection in the test, on both runtimes.
- **The fallback cancel (P6).** A pool of one cancels through `CancelToken::cancel_query_raw` over a socket from `Runtime::connect_tcp` (the peer address of the connection's own socket), so `tokio-postgres`'s `runtime` feature is not needed for it.
- **One contract on every runtime (P7).** The Postgres conformance suite runs on tokio and again on smol, in two modules of `tests/conformance.rs` (`tokio_runtime`, `smol_runtime`), each with its own `Harness` and `block_on` (`async_io::block_on` on smol, with no tokio runtime on the test thread). `just test-pg` and CI's Postgres job run both because they pass `--all-features`. The shared fixture opens its raw clients on the current tokio runtime, or on a background one when none runs.

Rejected: the trait with tokio alone (a smol user would write the adapter); cargo features without a trait (no runtime outside the list); a pool written from scratch (200 to 300 lines to keep); exposing `deadpool::managed::Pool<Manager>` (deadpool's version becomes kiseri's API); tokio's `time` for the cleanup deadline now and a rework later; a kiseri-owned connector trait (no connector crate fits as it is); `tokio-postgres`'s `runtime` on for every build (the no-tokio-runtime promise shrinks to no tokio `rt`); an unbounded wait (`Option<Duration>` or a zero for no limit); an executor crate for `SmolRuntime` (an extra dependency for a thread per connection); keeping `deadpool-postgres` (it calls `tokio::spawn`). Not done here: a TLS crate bundled into kiseri, runtimes beyond tokio and smol (a user implements the trait), the CLI on smol, and `kiseri-libsql`, whose `libsql` crate needs tokio.

### D68. The Postgres driver caches prepared statements and checks its connections (owner, 2026-12-15; plan-00011 P1 to P3, Q1 to Q4)

Updates D46 (the driver prepared every statement) and D67 (`recycle`, the `Runtime` trait). The difference from Kysely is K73.

- **A cache per connection (P1, Q1, Q3).** `PooledClient` owns a `Cache<Statement>` (`crates/kiseri-postgres/src/statement_cache.rs`): SQL text to statement, least recently used out first, a `HashMap` and a use counter (a miss scans at most the cache size, 100 by default, so no LRU crate). `PostgresDriverBuilder::statement_cache_size(usize)` sets the size; `0` turns it off, which is the behavior D46 had (a proxy that does not keep statements across queries needs that). An evicted or cleared `Statement` closes on the server when its last clone drops (`tokio-postgres` 0.7.19, `statement.rs`), so the session's statement count stays bounded by the cache size plus the statements in use. The three prepare sites go through `PooledClient::prepare_cached` (`run`, `open_rows`, and `open`, which now prepares before its `BEGIN`: a statement belongs to the session, and the `Transaction` holds the client).
- **A stale statement (P1).** After a schema change the server rejects a cached statement at the bind with SQLSTATE `0A000` ("cached plan must not change result type"; the text is localized, so the code is what is matched). A failed bind ran nothing, so `run` evicts the entry and, outside a transaction, prepares again and runs once more; inside one the transaction is already aborted, so the error is returned and the next run prepares afresh (`PostgresConnection::in_transaction` says which). The streams (`open_rows`, `open`) evict and return the error: a retry in `open` would return the `Transaction` that borrows the client on one path and use the client again on the other, which the borrow checker rejects, so `PooledClient::split` hands out the client and the cache separately and the failed bind evicts while the transaction holds the client. A schema statement (`CreateTable` to `DropIndex`) or raw SQL that returns no columns clears the cache of the connection that ran it (`changes_schema`), so a migration does not leave its own connection stale; the pool's other connections recover through the path above. Raw SQL with no columns includes a raw `insert`, which clears the cache each time it runs.
- **TCP settings reach the sockets (P2, Q2).** `tokio-postgres` applied `keepalives`, `keepalives_idle`, `keepalives_interval`, `keepalives_retries`, and `tcp_user_timeout` only to sockets it opened itself, and the driver opens them through `Runtime::connect_tcp`, so they were parsed and ignored (`TokioRuntime` turned keepalive on at the system's idle time, `SmolRuntime` set none). `connect_tcp` takes a third argument, `&TcpOptions`: a public, `#[non_exhaustive]` struct with getters (`keepalive`, `keepalive_idle`, `keepalive_interval`, `keepalive_retries`, `user_timeout`) that the manager fills from the parsed `Config` (`TcpOptions::from_config`, crate-private, so a custom runtime gets one only by being called). `socket2` (approved 2026-12-15, `rules.md`) is a direct, optional dependency behind `runtime-tokio` and `runtime-smol`, with its `all` feature (`with_retries` and `set_tcp_user_timeout` need it); one private helper, `apply_tcp_options` (`runtime/mod.rs`), takes a `SockRef` and is called by both runtimes after the connect, so `socket2` is in no public signature. The user timeout is set where `socket2` has it (Linux, Android, Fuchsia, Cygwin); the probe interval and retry count where it sets them (most Unix systems and Windows); elsewhere a setting is skipped, not an error. A value the system refuses, such as a retry count of zero, fails the connect as it did in `tokio-postgres`. A Unix socket has no TCP settings. With `keepalives=0` the socket is left as the system has it.
- **A health check of an idle connection (P3, Q2, Q3).** `Manager::recycle` still drops a closed client, and now also sends an empty simple query (`simple_query("")`, one round trip, no statement) to one idle for at least `health_check_after` (30 s by default; `PostgresDriverBuilder::health_check_after(Option<Duration>)`, `None` never checks), raced against the connect limit (the shorter of the builder's `connect_timeout`, 5 s by default, and the string's) through `Runtime::sleep`, so there is no second timeout setting. A failure or a timeout returns a `RecycleError`: deadpool drops the object and opens a fresh connection in the same `get`. A keepalive does not reach a Unix socket and takes minutes on a dead link; the check covers both and costs one timeout. The idle time is `Metrics::last_used`, which deadpool 0.13.1 counts from the last successful recycle (the last checkout), not from the last return, so it can only overstate the idle time; the cost is one check too many for a connection that was used for a while, never one too few (a `last_returned` stamp on `PooledClient` would be exact and is not worth the field). The wait for a free connection counts a running check like a running `create` (`Manager::checkout` does not give up while `creating` is nonzero), so `ConnectionBusy` is not reported for a connection that is being replaced; the longest a checkout takes after a dead link is the check's timeout plus one connect. Tests (`driver/tests.rs`, on tokio and smol): a pool of one behind the stalling proxy, the link stops, a checkout after the idle time gets a fresh connection that answers within the connect timeout; with `None` the dead connection is handed out at once and its query does not answer.
- **Measured (P1).** `just bench`, Postgres 18.7 in a container on localhost, microseconds per run of one repeated select: the driver took 311.7 before the cache and 147 to 188 with it (296 to 310 with the cache off), against 131 to 137 for a client that prepares once and 292 to 320 for one that prepares each run.

Rejected: a check on every checkout (a round trip for every query); a separate timeout setting for the check; keepalive alone (no Unix socket, minutes of retransmission); `socket2` through `tokio`'s own socket types alone (they lack the retry count and the user timeout); a settings struct a user builds for a runtime (the connection string is the one source); a cache shared by the pool (a statement belongs to a session); an LRU crate (a hundred entries); a retry inside a transaction (it is aborted, and the retry would run in a broken one); matching the error's message text (localized); a retry for the streams (the borrow above).
