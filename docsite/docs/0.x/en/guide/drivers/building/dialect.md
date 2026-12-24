---
title: The dialect
description: The Dialect, QueryCompiler and DefaultQueryCompiler hooks, DialectAdapter, and DatabaseIntrospector you implement to teach Kiseri the SQL of a database.
---

# The dialect

A dialect is the one value a user hands to `Kiseri::new`. It builds the four pieces that an instance shares: the compiler, the adapter, the introspector, and the driver. Most of them are small.

## `Dialect`

`Dialect` is object-safe and has five methods. The first four are required:

| Method | Returns |
| --- | --- |
| `create_query_compiler()` | An `Arc<dyn QueryCompiler>` that writes the SQL |
| `create_adapter()` | An `Arc<dyn DialectAdapter>` that states what the database supports |
| `create_introspector()` | An `Arc<dyn DatabaseIntrospector>` that reads tables and columns |
| `create_driver()` | An `Arc<dyn Driver>`, the one every query of the instance runs on |
| `default_cancel_strategy()` | The `CancelStrategy` for a dropped query unless a builder says otherwise. The default is `CancelQuery` |

Follow the official dialects for the constructors: `new(driver)` takes the driver, `compile_only()` is `new(NoDriver)` so that the SQL can be compiled without a database, and `cancel_strategy(strategy)` is a chained setter for the default strategy.

## The query compiler

`QueryCompiler` has one method, `compile_query(&self, node, query_id)`, which turns a query tree into a `CompiledQuery`. You almost never implement it. Implement `DefaultQueryCompiler` on a unit struct instead and override the hooks where your database differs; a blanket implementation makes the type a `QueryCompiler`. The compiler holds no per-query state, so one serves every thread.

Every hook has a default, and the defaults write Postgres-style SQL:

| Hook | Writes | Default |
| --- | --- | --- |
| `get_left_identifier_wrapper`, `get_right_identifier_wrapper` | The characters around an identifier | `"` and `"` |
| `get_current_parameter_placeholder(n)` | The placeholder for parameter `n`, counted from 1 | `$1`, `$2`, ... |
| `get_typed_parameter_placeholder(n, value)` | The placeholder for parameter `n` when it must name the type of the value, as ClickHouse's `{p1:Int64}` does. Use only the type of `value`, never its content: the result goes into the SQL as it is | Calls `get_current_parameter_placeholder(n)` |
| `sanitize_identifier(identifier)` | An identifier with each wrapper character doubled | Doubles the wrapper characters |
| `sanitize_string_literal(value)` | Text for a single-quoted literal | Doubles each `'` |
| `sanitize_json_path_member(value)` | A member name for the `'$."name"'` path of `ArrowPath` and `ArrowTextPath` | Doubles `'`, and puts a backslash before `"` and `\` |
| `append_string_literal(sql, value)` | A quoted literal, through `sanitize_string_literal` | `'...'` |
| `get_auto_increment()` | The keyword of an auto-incrementing column | `auto_increment` |
| `append_immediate_value(sql, value)` | A value written into the SQL text rather than bound, as in a column default | Null, booleans, integers, finite floats, and text. Anything else is `Error::InvalidImmediateValue` |
| `visit_default_insert_value(sql)` | The `default` keyword of an insert row | `default` |
| `visit_default_values(sql)` | What an insert with no columns and no rows writes after the table | `default values`. MySQL has no such clause and writes `() values ()` |
| `index_using_before_on()` | Whether `create index` writes `using <method>` before `on <table>` | `false`, the Postgres order. MySQL puts the method first |
| `get_cast_data_type(data_type)` | The type name that `cast(.. as <type>)` writes for a listed data type | The name as given. A database whose `cast` takes other names than its column types maps them here: MySQL casts to `char`, not `text` |
| `parenthesize_json_reference()` | Whether a JSON reference (`"doc"->'k'`, `"doc"->>'$."k"'`) is written inside parentheses | `false`. A database whose `->` binds looser than a comparison needs them: DuckDB reads `"doc"->'k' = $1` as `"doc"->('k' = $1)`, so it writes `("doc"->'k') = $1` |
| `paginate_with_offset_fetch()` | Whether `limit` and `offset` write `offset <n> rows fetch next <n> rows only`, with an `order by` added when the query has none | `false`: `limit` and `offset`. SQL Server writes the other form |
| `returning_as_output()` | Whether `returning` is written as `output`, in the middle of the statement, with `inserted.` or `deleted.` before each column | `false`: `returning` at the end |
| `recursive_keyword()` | Whether a recursive `with` writes `recursive` | `true`. T-SQL rejects the keyword |
| `get_delete_using_keyword()` | The keyword that starts the extra tables of a `delete` | `using`. T-SQL writes `from` |
| `get_merge_terminator()` | The text that ends a `merge` | Nothing. T-SQL needs `;` |
| `get_column_data_type(data_type)` | The type a column definition or `alter column` writes for a listed data type | The name as given. SQL Server maps `boolean`, `uuid`, `text`, `json`, `timestamp`, and `timestamptz`; `cast` keeps `get_cast_data_type` |
| `get_add_column_keyword()`, `add_columns_share_keyword()`, `get_alter_column_type_keyword()` | The `add column` keyword (once for columns added in a row, or on each), and the `type` keyword after `alter column "c"` | `add column`, repeated, and `type`. T-SQL writes `add` once and no `type`. Each string ends in a space, because the name follows it |
| `set_operations_write_distinct()` | Whether `union`, `intersect`, and `except` without `all` write `distinct` | `false`. ClickHouse refuses a bare `union` and keeps duplicates after a bare `intersect` |
| `wrap_ordered_set_operations()` | Whether a set operation with an `order by`, `limit`, or `offset` is written as `select * from (..) order by ..` | `false`. ClickHouse gives a trailing `limit` to the last query only |
| `update_as_alter_table()` | Whether an update is written as `alter table <table> update <column> = <value>` | `false`: `update <table> set ..` |
| `write_where_true()` | Whether an update or a delete with no condition ends in `where true` | `false`: nothing |
| `rename_table_statement()` | Whether `rename_to` writes `rename table <table> to <name>` | `false`: `alter table <table> rename to <name>` |
| `check_clause(clause)` | Whether the database can run a `Clause` (`unique`, a foreign key, a temporary table, a lateral join, `between symmetric`, `using` in a delete, `within group`, a table wildcard argument, `intersect all`, `except all`, a parenthesized set operand, `returning` on an insert, an update, or a delete, `on conflict`, a full join, `filter (where ..)`, `materialized`) | Accepts every clause |

Two hooks protect against SQL injection, and an override must keep their contract. `sanitize_identifier` must return text that is one identifier between the wrappers whatever the input holds. `sanitize_string_literal` must return text that cannot end the literal early under any setting of the server. Postgres writes a text literal as `E'...'` with `\` and `'` doubled, so that it reads the same whatever `standard_conforming_strings` is set to. The SQLite compiler overrides the placeholder (`?`), the auto-increment keyword (`autoincrement`), and the default insert value (SQLite has no `default` there, so it writes `null`):

```rust
use kiseri::query_compiler::DefaultQueryCompiler;

#[derive(Clone, Copy)]
struct OwlQueryCompiler;

impl DefaultQueryCompiler for OwlQueryCompiler {
    fn get_current_parameter_placeholder(&self, _parameter_number: usize) -> String {
        "?".to_owned()
    }
}
```

A database that lacks a clause says so in `check_clause`, so `compile()` returns an error instead of SQL the database would reject. Match the clauses it refuses, return `clause.unsupported_by("Owl DB")` for them, and accept the rest. `Clause` can gain variants, so keep the `_` arm. The SQLite compiler refuses `LateralJoin`, `BetweenSymmetric`, `DeleteUsing`, `WithinGroup`, `TableWildcardArgument`, `IntersectAll`, `ExceptAll`, `ParenthesizedSetOperand`, `OnConstraint`, `DistinctOn`, `RowLock`, `MergeInto`, and the MySQL-only `InsertIgnore`, `OnDuplicateKeyUpdate`, `UpdateOrderByLimit`, `DeleteOrderByLimit`, `ModifyColumn`, `AddIndex`, and `Unsigned`. The Postgres compiler refuses `InsertOrAction`, `ReplaceInto`, `JsonPath`, and the same seven MySQL-only clauses. `Clause` also names `InsertReturning`, `UpdateReturning`, `DeleteReturning`, `OnConflict`, `FullJoin`, `FilterWhere`, and `MaterializedCte`, for a database that cannot run those, and eight more that MySQL rejects: `UpdateFrom`, `Deferrable`, `CreateIndexIfNotExists`, `DropIndexIfExists`, `PartialIndex`, `WithBeforeInsert`, `KeyRowLock` (`for no key update` and `for key share`), and `OffsetWithoutLimit`. Two more, `ForShare` and `JsonOperatorChain` (the `->` and `->>` operators), are the ones MariaDB rejects besides `LateralJoin`, `JsonPath`, and `UpdateReturning`. Seven more clauses came with DuckDB, which is the only dialect that refuses them: `InsertOrAbortFailRollback` (`insert or abort`, `or fail`, and `or rollback`, checked beside `InsertOrAction`, which means any `insert or <action>`), `AutoIncrement`, `Identity`, `StoredGeneratedColumn`, `ForeignKeyAction` (`cascade`, `set null`, and `set default` on a foreign key), and `Savepoint` and `IsolationLevel`, which a transaction checks through the adapter flags below and not through `check_clause`. SQLite and Postgres accept all seventeen of the earlier ones:

```rust
use kiseri::Result;
use kiseri::query_compiler::{Clause, DefaultQueryCompiler};

#[derive(Clone, Copy)]
struct OwlQueryCompiler;

impl DefaultQueryCompiler for OwlQueryCompiler {
    fn check_clause(&self, clause: Clause) -> Result<()> {
        match clause {
            Clause::LateralJoin => Err(clause.unsupported_by("Owl DB")),
            _ => Ok(()),
        }
    }
}
```

Test the compiler the way the official ones are tested: build a query on `compile_only()` and compare `sql` and `parameters` with the text you expect, for each statement kind.

## The adapter

`DialectAdapter` states what the database can do, for the code that has to work around a gap. All its methods have a default, so an adapter overrides only what is true:

| Method | Default | Override it when |
| --- | --- | --- |
| `supports_returning()` | `false` | The database accepts `returning` on insert, update, and delete |
| `supports_transactional_ddl()` | `false` | DDL runs inside a transaction and rolls back with it |
| `supports_transactions()` | `true` | The database has no transactions. A [seed](/guide/cli/seeds) then runs without one, and one that fails keeps the rows it already wrote. Starting a transaction is still for your driver to refuse |
| `supports_savepoints()` | `true` | The database has no savepoints. `savepoint`, `rollback_to_savepoint`, and `release_savepoint` then fail with `Error::UnsupportedClause` before any SQL, which matters when even a parse error aborts the open transaction, as on DuckDB |
| `supports_isolation_levels()` | `true` | The database has no isolation levels. A transaction that sets one then fails with `Error::UnsupportedClause` before it begins. An access mode is not affected |
| `supports_create_if_not_exists()` | `true` | `create table if not exists` does not run, as on SQL Server. The migrator then looks for its table first and creates it without the clause, and a builder that asks for `if_not_exists` is refused with `Clause::CreateTableIfNotExists` |
| `savepoint_statements(command)` | `savepoint`, `rollback to`, `release` | The savepoint syntax differs. Each `SavepointCommand` (`Create`, `RollbackTo`, `Release`) returns the statements to send, each before the quoted name (each string ends in a space) and each on its own, and a command with an empty list sends nothing. T-SQL creates with `save transaction`, rolls back with `rollback transaction` and saves again, and has no release |
| `current_schema_query()` | `select current_schema() as schema` | The database names its current schema another way. The migrator runs this statement, which returns one row with one column named `schema`, to find its own table |
| `acquire_migration_lock(db)` | No lock | Two migrators could run on one database at once, as on a pool. Take a lock on the connection the migrator holds, and return a `MigrationLock` that holds your own state (an owner id, say), or `MigrationLock::none()` |
| `renew_migration_lock(db, lock)` | Does nothing | Your lock can lapse. The migrator calls it as the first statement of every migration, inside the migration's transaction. Extend the lease, and fail with `MigrationError::LockLost` when another run owns the lock now |
| `release_migration_lock(db, lock)` | No lock | You took one. Free only the lock `lock` names |
| `migration_lock_needs_session()` | `true` | Your lock is visible to every session until you release it, such as a table. The migrator then runs on a driver whose `keeps_session()` is `false` |

The SQLite adapter overrides the first two and leaves the lock alone, because the migrator already holds SQLite's single connection. The Postgres adapter also takes a session-level advisory lock for the migrator.

```rust
use kiseri::dialect::DialectAdapter;

struct OwlAdapter;

impl DialectAdapter for OwlAdapter {
    fn supports_returning(&self) -> bool {
        true
    }
}
```

## The introspector

`DatabaseIntrospector` reads a database's own catalog. It has two methods, and each takes the `QueryCreator` to run the catalog queries through, so introspection also works inside a transaction:

| Method | Returns |
| --- | --- |
| `get_schemas(db)` | A `Vec<SchemaMetadata>`. A database without schemas, such as SQLite, returns an empty list |
| `get_tables(db, options)` | A `Vec<TableMetadata>`: each table and view with its `ColumnMetadata` (name, data type as the database names it, whether it is auto-incrementing, nullable, or has a default) |

`DatabaseMetadataOptions` says whether to include the migrator's table: leave it out unless `with_internal_tables` is set, and honor `migration_table` when it names another table than `kiseri_migration`. The `kiseri::introspection::query` function runs a catalog query through the creator. It takes the SQL as an `AssertSqlSafe<&'static str>`, so the text is compiled into your crate and holds no input, and the parameters are bound with your dialect's placeholders.

```rust
use kiseri::driver::BoxFuture;
use kiseri::introspection::{DatabaseIntrospector, DatabaseMetadataOptions, SchemaMetadata, TableMetadata};
use kiseri::{QueryCreator, Result};

struct OwlIntrospector;

impl DatabaseIntrospector for OwlIntrospector {
    fn get_schemas<'a>(&'a self, _db: &'a QueryCreator) -> BoxFuture<'a, Result<Vec<SchemaMetadata>>> {
        Box::pin(async move { Ok(Vec::new()) })
    }

    fn get_tables<'a>(
        &'a self,
        _db: &'a QueryCreator,
        _options: DatabaseMetadataOptions,
    ) -> BoxFuture<'a, Result<Vec<TableMetadata>>> {
        Box::pin(async move { Ok(Vec::new()) })
    }
}
```

## Putting it together

```rust
use std::sync::Arc;

use kiseri::dialect::{Dialect, DialectAdapter};
use kiseri::driver::{CancelStrategy, Driver, NoDriver};
use kiseri::introspection::DatabaseIntrospector;
use kiseri::query_compiler::QueryCompiler;

#[derive(Clone)]
pub struct OwlDialect {
    driver: Arc<dyn Driver>,
    cancel_strategy: CancelStrategy,
}

impl OwlDialect {
    pub fn new(driver: impl Driver + 'static) -> Self {
        Self { driver: Arc::new(driver), cancel_strategy: CancelStrategy::default() }
    }

    pub fn compile_only() -> Self {
        Self::new(NoDriver)
    }
}

impl Dialect for OwlDialect {
    fn create_query_compiler(&self) -> Arc<dyn QueryCompiler> {
        Arc::new(OwlQueryCompiler)
    }

    fn create_adapter(&self) -> Arc<dyn DialectAdapter> {
        Arc::new(OwlAdapter)
    }

    fn create_introspector(&self) -> Arc<dyn DatabaseIntrospector> {
        Arc::new(OwlIntrospector)
    }

    fn create_driver(&self) -> Arc<dyn Driver> {
        Arc::clone(&self.driver)
    }

    fn default_cancel_strategy(&self) -> CancelStrategy {
        self.cancel_strategy
    }
}
```

With that, `Kiseri::new(OwlDialect::new(driver))` runs queries, and `Kiseri::new(OwlDialect::compile_only())` compiles them. The next step is [testing the driver](/guide/drivers/building/testing).
