# SQLite examples

Runnable programs for `kiseri-sqlite`, from the first query to migrations. Each one is self-contained: it opens an in-memory database, builds its own tables, and prints what it does. Run one from the repository root:

```sh
cargo run -p kiseri-sqlite --example <name>
```

| Example | What it shows | Run |
| --- | --- | --- |
| [`01_basic`](01_basic.rs) | Open a database, create a table with the schema builder, insert rows, select them, and read values from a `Row` | `cargo run -p kiseri-sqlite --example 01_basic` |
| [`02_filtering_and_sorting`](02_filtering_and_sorting.rs) | `where_` (comparison, `in`, `like`, `is null`, `or` groups), `order_by`, `limit` and `offset`, `execute_take_first` and `execute_take_first_or_throw` | `cargo run -p kiseri-sqlite --example 02_filtering_and_sorting` |
| [`03_joins`](03_joins.rs) | Table and column aliases, `inner_join`, `left_join`, `select_all_from`, `group_by` and `having` | `cargo run -p kiseri-sqlite --example 03_joins` |
| [`04_insert_update_delete`](04_insert_update_delete.rs) | Multi-row inserts, `returning`, `update_table`, `delete_from`, and the counts `execute_result` reports | `cargo run -p kiseri-sqlite --example 04_insert_update_delete` |
| [`05_from_row`](05_from_row.rs) | `#[derive(FromRow)]` with `Option`, `rename`, `default`, `try_from`, and `flatten`, and the `_as` execute methods | `cargo run -p kiseri-sqlite --example 05_from_row` |
| [`06_transactions`](06_transactions.rs) | A transaction closure that commits or rolls back, a transaction you end yourself, and a savepoint | `cargo run -p kiseri-sqlite --example 06_transactions` |
| [`07_raw_sql`](07_raw_sql.rs) | `sql::raw`, `AssertSqlSafe`, bound values, and `sql::id`: which to use when | `cargo run -p kiseri-sqlite --example 07_raw_sql` |
| [`08_schema_and_introspection`](08_schema_and_introspection.rs) | `create_table`, `alter_table`, indexes, `drop_table`, and `introspection().get_tables()` | `cargo run -p kiseri-sqlite --example 08_schema_and_introspection` |
| [`09_migrations`](09_migrations.rs) | A `Migrator` over SQL files in [`migrations/`](migrations) and one inline migration: run, `status`, rollback | `cargo run -p kiseri-sqlite --example 09_migrations` |
| [`10_streaming`](10_streaming.rs) | `stream` and `stream_as` read in chunks, and stopping early | `cargo run -p kiseri-sqlite --example 10_streaming` |
| [`11_value_types`](11_value_types.rs) | JSON, UUID, and date and time values, as stored and as read back. Needs the `json`, `uuid`, and `jiff` features | `cargo run -p kiseri-sqlite --example 11_value_types --features json,uuid,jiff` |

The data comes from Harry Potter and Dan Brown's novels. The crates are unreleased, so the examples build against this checkout.
