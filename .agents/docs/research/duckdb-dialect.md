# DuckDB's SQL dialect against Kiseri's compilers

updated: 2026-12-21

Research for roadmap DR-2 (target v0.6.0), the compiler, adapter, introspector, migrator, and conformance side; the crate side is `research/duckdb.md`. Every probe ran on DuckDB 2.0.1 (current stable, LTS to 2027-10-22, per duckdb.org/release_calendar, checked 2026-12-21) through the CLI and the Python package, and on 1.4.4 where marked; the Rust probes used `duckdb` 1.20001.0 (`bundled`, `json`). Docs read: `duckdb-web/docs/2.0` (`sql/indexes`, `insert`, `alter_table`, `create_table`, `create_index`, `transactions`, `connect/concurrency`), fetched 2026-12-21. Kiseri is `main` at v0.5.0 (`77dd891`); Kysely at `5c32a230`.

## Answer in one paragraph

Base the DuckDB compiler on Postgres: DuckDB's parser is Postgres-derived, and `returning` (insert, update, delete), `on conflict .. do update .. where` with `excluded`, `filter (where)`, `distinct on`, `lateral`, `full join`, `[not] materialized`, `with` before a write, `merge into`, `update .. from`, `delete .. using`, `ilike`, `default values`, and `$n` placeholders all run unchanged. What differs: no row locks, no savepoints, no isolation levels (only `read only`), no auto-increment keyword (a sequence default instead), no foreign-key `cascade`/`set null`/`set default`, no partial index, one `alter table` action per statement and several forms missing, `->` binding looser than `=`, and error kinds that only the message text carries. DDL is transactional (both community Kysely dialects get this wrong or disagree), every error aborts a 2.0.1 transaction, and a `commit` after that succeeds while rolling back. The migrator needs no lock beyond one writer connection.

## 1. Compiler

### Differences from `PostgresQueryCompiler`

| Topic | DuckDB 2.0.1 (1.4.4 where noted) | Consequence |
| --- | --- | --- |
| Identifier quoting | `"` with `""` doubled. Backticks also work (1.4.4: parse error). Case-insensitive but case-preserving: `"Mixed"` and `"mixed"` collide. | Keep `"`. The introspector compares names case-insensitively. |
| Placeholders | `?`, `$1`, and `$2,$1` work, including `limit ?`, `doc -> ?`, `typeof(?)`. Mixing named and positional is an error. | Keep `$n`. |
| String literals | A backslash is literal (`'a\b'` has 3 characters); no `standard_conforming_strings`-like setting exists (`duckdb_settings()`). | Keep the default escaping (double `'`). |
| `on conflict` | `do nothing`, `do update set .. where`, `excluded.*` work. `on conflict (id) where ..` is a Binder Error; `on constraint` is "not supported yet". Duplicate keys inside one `values` list with `do update` keep the first row and raise no error (Postgres errors). | Refuse `OnConstraint`; document the target-`where` gap and the duplicate-row behavior. |
| `insert or ..` | `or replace` (needs a single unique or primary key) and `or ignore` work; `or abort`, `or fail`, `or rollback`, `replace into`, `insert ignore`, `on duplicate key update` are parse errors. | `Clause::InsertOrAction` is one clause; it needs a split to allow two forms and refuse three. |
| `default values` | Works; `() values ()` is a parse error. | Default hook. |
| Row locks | `for update` and every lock form are parse errors (1.4.4: "SELECT locking clause is not supported!"). | Refuse `RowLock` (and so `ForShare`, `KeyRowLock`). |
| `between symmetric` | Parse error (1.4.4: not implemented). | Refuse. |
| JSON | `json` type and extension in the bundled build; `->`, `->>`, `->'$."a"."b"'`, `->>'$."arr"[1]'`, `[#-1]` work; `[last]` is a Binder Error. | Allow `JsonPath` and `JsonOperatorChain`. |
| `->` precedence | `a -> 'k' = x`, `a -> 'k' is not null`, `a -> 'k' \|\| 'x'`, `a -> 'k' -> 'n' > 1` fail (`json_extract(JSON, BOOLEAN)`): `->` binds looser than comparison. `->>` and parenthesized `(a -> 'k') = x` work. The JSON reference printer writes no parentheses (`crates/kiseri/src/query_compiler/default_query_compiler.rs:1699-1735`). | A hook that parenthesizes a JSON reference. |
| Casts | `text`, `varchar`, `bigint`, `double precision`, `int8`, `::int` work. | No override of `get_cast_data_type`. |
| Aggregates, division, nulls | `sum(int)` is HUGEINT, `avg` DOUBLE, `count` BIGINT; `7/2 = 3.5` (`//` is integer division); NULLS LAST for ASC and DESC by default. | The driver decodes HUGEINT in i64 range; document `/` and null order. |
| Auto-increment | `auto_increment`, `autoincrement`, `generated .. as identity`, `serial`, `identity` all fail; `integer primary key` does not auto-fill; `unsigned` is a parse error (`uinteger` is a type). `create sequence s` with `default nextval('s')` works, fills on `returning`, shows as `nextval('s')` in `duckdb_columns().column_default`, and does not roll back. Kysely's community dialect throws in `getAutoIncrement`. | Refuse `auto_increment`, identity, `stored`, `unsigned` at `compile()`; document the sequence default. |
| `create index` | Column lists with `desc`, `using art` (before the columns only), `if not exists`, expression indexes, `unique` work. `using btree`/`hash` unknown; partial indexes "not supported currently"; `nulls not distinct`, `include`, a schema-qualified index name are parse errors. | `index_using_before_on` false; refuse `PartialIndex`. |
| `drop index` | `drop index [if exists] name [cascade]`; `on t` and `concurrently` are parse errors. | `drop_index_on_table` false. |
| `merge into` | Matched update and delete with `and`, not matched insert, `not matched by source`, `using (id)`, `returning *` work (2.0.1 and 1.4.4). | Allow `MergeInto`. |
| `explain` | `explain`, `explain analyze`, `explain (analyze)`, `explain (format json\|text\|yaml\|html\|graphviz)`, combined forms work; result columns `explain_key`, `explain_value`. `xml`, `traditional`, `tree` raise; `verbose`, `costs`, `extended` not implemented. | Default explain hooks; `Clause::ExplainFormat` is all-or-nothing, so the refused formats stay server errors or need a split. |
| Multi-table and ordered writes | `update a, b set ..`, `delete from a, b using ..`, and `order by` or `limit` on update and delete are parse errors; `update .. from`, `delete .. using`, aliases work. | Refuse `MultiTableUpdate`, `MultiTableDelete`, `UpdateOrderByLimit`, `DeleteOrderByLimit`. |
| Schemas, views, `truncate` | `create schema [if not exists]`, views (no materialized), `truncate [table] t` work; `truncate .. restart identity` and `cascade` do not. | Raw SQL only; Kiseri has no builder for them (K34). |

### `alter table`

| Form | Result |
| --- | --- |
| `add column [if not exists]`, with `default` | OK |
| `add column .. not null default 0` or `unique` | OK on 2.0.1; 1.4.4 "not yet supported" |
| `add column .. references`, `check`, `primary key`, `generated` | "not supported yet" |
| `drop column [if exists]` | OK, but fails when an index depends on it or on a later column |
| `rename column`, `rename to` | OK, but a Dependency Error when an index depends on it |
| `alter column set data type [using]`, `set`/`drop default`, `set`/`drop not null` | OK; `type` and `set not null` fail while an index depends on the column |
| `add constraint unique` or `primary key` | OK on 2.0.1; 1.4.4 not supported |
| `add constraint check` or `foreign key`, `drop constraint`, `rename constraint` | Not supported |
| Several actions in one statement | "Only one ALTER command per statement is supported" |

### Other DDL

- `create table`: `if not exists`, `or replace`, `temporary`, `as select`, `generated always as (..) [virtual]`, named constraints work; `stored` generated columns and `like` do not.
- Foreign keys are enforced inline and as table constraints; `on delete|update cascade|set null|set default` are rejected at parse, `restrict` and `no action` work; `deferrable` is a parse error. A referenced table cannot be dropped, even with `cascade`.
- `select`, `order`, `end` as bare column names are parse errors; `count`, `year`, `name`, `user`, `index` are fine.
- ART indexes: an update of an indexed column is delete plus insert per 2048-row chunk, so `update t set i = i + 1` over 3000 primary-key rows fails with `Duplicate key "i: 2048"` (2.0.1 and 1.4.4); updating any column of a referenced parent row fails. ART indexes must fit in memory when built.

## 2. Transactions

| Topic | Result |
| --- | --- |
| Transactional DDL | Yes: `create table`, `alter`, `create index`, `drop table` roll back (2.0.1, 1.4.4). Community dialects: `kysely-duckdb` says no, `@oorabona/kysely-duckdb` says yes. |
| Savepoints | None: `savepoint`, `rollback to`, `release` are parse errors; the Rust `Transaction` has no `savepoint()`. |
| Isolation | `set transaction` and `begin .. isolation level` are parse errors. `begin transaction read only` works and refuses writes. |
| Abort after an error | 2.0.1: every error, parse and binder errors included, aborts the transaction; later statements fail with "Current transaction is aborted (please ROLLBACK)", and `commit` then succeeds while rolling back. 1.4.4: only runtime errors abort. |
| `interrupt` | Inside a transaction it aborts it (same silent-rollback commit); outside, the connection stays usable. |
| Conflicts | Optimistic, never blocking: a second writer of the same row gets "Conflict on update!"; two inserts of one key both succeed and the loser fails at commit; two `create table x` give "Catalog write-write conflict on create". |
| Visibility | Snapshot reads; a transaction sees its own DDL, others do not. Temp tables are per connection. |
| Processes | A second process opening a file a writer holds fails with "Could not set lock on file .. Conflicting lock". |

## 3. Migrator

- **Lock.** No advisory lock (`pg_try_advisory_lock`, `get_lock` do not exist), and a lock row does not block (conflicts surface at commit). One writer connection per database, as on SQLite, with the OS file lock across processes: the adapter's default `MigrationLock::none()` applies.

- **Adapter.** `supports_returning` true, `supports_transactional_ddl` true, the default `current_schema_query` returns `main`.

- **Migration table.** The current `create table if not exists "kiseri_migration" (..)` with `varchar(255)`, `bigint`, `integer`, `timestamp` runs twice cleanly; the insert with `current_timestamp` stores wall-clock time in the session `TimeZone`; `cast("executed_at" as text)` gives `2026-12-21 05:23:16.823777`, so the status check (`len >= 19`) holds; `delete .. where "name" = $1` works. A step in a transaction works; the migrator's rollback after an error covers the 2.0.1 abort.

- **Introspector.** `duckdb_columns()` joined with `duckdb_tables()` and `duckdb_views()` (richer than `information_schema`, which reports `is_nullable` as text and lists the temp catalog):

  ```sql
  select c.schema_name as "schema", c.table_name as "table", t.table_type,
         c.column_name as "column", c.is_nullable, c.column_default is not null as has_default,
         coalesce(regexp_matches(c.column_default, '^nextval\('), false) as auto_incrementing,
         c.data_type as "type", c.comment as column_description
  from duckdb_columns() c
  inner join (select database_name, schema_name, table_name, 'table' as table_type from duckdb_tables()
              union all select database_name, schema_name, view_name, 'view' from duckdb_views()) t
    on t.database_name = c.database_name and t.schema_name = c.schema_name and t.table_name = c.table_name
  where c.database_name = current_database() and not c.internal
  order by c.schema_name, c.table_name, c.column_index
  ```

  Schemas come from `duckdb_schemas()` (`main` is flagged internal, so do not filter on it). Hide the migration table case-insensitively. A `nextval(..)` default means auto-incrementing and no default value. Views read as nullable with no default; types come back upper case (`INTEGER`, `DECIMAL(10,2)`); foreign keys are in `duckdb_constraints()`.

## 4. Conformance

### Draft `Profile`

| Field | Value |
| --- | --- |
| `reports_insert_id`, `first_insert_id` | false |
| `native_value_types`, `temp_tables`, `transactional_ddl`, `aborts_after_error` | true |
| `returning_insert`, `returning_update`, `returning_delete`, `on_conflict`, `update_from`, `with_before_insert`, `materialized_ctes`, `aggregate_filter`, `index_if_exists`, `inline_references`, `functional_indexes`, `not_null_names_table` | true |
| `drop_index_on_table`, `partial_indexes`, `multi_table_writes`, `uuid_as_text`, `view_columns_keep_shape`, `json_as_text`, `unique_names_table` | false |
| error codes | `None`: kinds come from the message text |
| `text_type`, `cast_integer`, `cast_float` | `"text"`, `"bigint"`, `"double"` |
| `explain_format`, `explain_options` | `Some(Json)`, `"analyze"` |
| `endless_number` | `(select count(*) from range(100000000000) t(r) where hash(r) % 2 = 0)` |
| `slow_number` | `(1000000 + (select count(*) from range(300000000) t(r) where hash(r) % 2 = 0))` (about 1.1 s) |

### Cases that fail as written

| Case | Why | Needs |
| --- | --- | --- |
| `nested_savepoints_roll_back_to_the_right_point`, `a_failed_statement_can_be_undone_with_a_savepoint`, `a_savepoint_name_cannot_carry_sql` | No savepoints; the parse error also aborts the transaction. `savepoint_command` (`transaction.rs`) does not go through `check_clause`. | A `savepoints` field and a refusal before the database. |
| `transaction_settings_follow_the_profile`, `a_closure_transaction_follows_the_settings_profile` | Read-only works, isolation does not. | Split the settings profile into access mode and isolation. |
| `create_table_runs_with_columns_defaults_and_constraints` | `on_delete(Cascade)` is a parse error. | A foreign-key-actions field. |
| `a_second_statement_in_one_query_is_rejected` and the check in `a_raw_statement_creates_a_view_that_reads_back` | `duckdb-rs` runs every statement of a multi-statement string (`create view v1 as select 1; drop table spell` did both). | The driver rejects a second statement (security). |
| `a_failed_statement_aborts_the_transaction_where_the_database_says_so`, `a_closure_that_swallows_an_error_commits_only_where_the_transaction_survives` | Pass only if the driver tracks the abort, since `commit` reports success. | Driver rule. |
| `introspection_lists_tables_views_and_columns` | Needs the `nextval` rule. | Introspector. |
| Inserts without an id (house, spell, wizard, artifact) | No auto-increment. | A DuckDB seed with sequences started past the seed ids. |
| The five constraint-violation cases | No codes: `violates unique constraint`, `violates primary key constraint`, `Violates foreign key constraint`, `NOT NULL constraint failed: spell."name"`, `CHECK constraint failed`. | Message mapping in the driver. |

Everything else, mirrored as SQL on a DuckDB seed, passed.

## 5. Prior art

- **`kysely-duckdb`** (runoshun, 0.4.0, 2026-05-04, MIT, about 16 k npm downloads a month, commit `cc0b242`): overrides only the `?` placeholder, bare explain wrappers, and a throwing `getAutoIncrement`; its adapter claims no transactional DDL (wrong) and a no-op lock; its introspector reads `information_schema` with auto-increment always false and compares `table_type` with `view` while DuckDB returns `VIEW`.
- **`@oorabona/kysely-duckdb`** (0.5.1, 2025-10-05): maps types in the compiler; its `visitInsertOrReplace` and `visitInsertOrIgnore` are not Kysely hooks (no hit at `5c32a230`).
- Others: `@vicary` 0.2.5, `@coji/kysely-duckdb-wasm` 0.6.1, `@20chan` 0.1.0.
- SeaQuery, SQLx, and Knex have no DuckDB backend (SeaQuery discussion #839, SQLx issue #3186, Knex #6101); Diesel has the third-party `better-duck-diesel` 0.1.0-beta.8; `@duckdbfan/drizzle-duckdb` 2.7.0 rejects `SAVEPOINT` and `SET TRANSACTION`; SQLAlchemy's `duckdb_engine` and goose use sequences for auto-increment.

## 6. Candidate Kysely differences

Refusals at `compile()` (`RowLock`, `BetweenSymmetric`, `OnConstraint`, the MySQL write forms, `PartialIndex`, auto-increment, identity, stored generated columns, foreign-key actions, part of `insert or`), the parenthesized JSON reference, the sequence default for keys, transactional DDL against the community dialects, savepoints refused, isolation refused, the 2.0.1 abort mapped to an aborted transaction, `insert_id` none, error kinds from messages, no migration lock, the introspector over `duckdb_columns()`, and the `on conflict` duplicate-row behavior.

## Not verified

A real Kiseri DuckDB driver (only mirrored SQL); non-UTC `TimeZone` in the migrator beyond one probe; HUGEINT, UUID, TIME, and TIMESTAMPTZ decoding; two `Connection::open` calls on one file in one process (`research/duckdb.md` 4.4 saw writes lost); multi-process Quack; the 1.4 LTS end of life; `explain analyze` on a write (it may execute).
