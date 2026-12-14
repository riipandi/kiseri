# Examples

Runnable programs that show Kiseri against a real database. Every example lives here, one crate per folder; no crate has an `examples/` folder of its own. The SQLite examples are self-contained: each opens an in-memory database, builds its own tables, and prints what it does. They are listed in learning order, from a first query to value types. Run one from anywhere in the repository:

```sh
cargo run -p example-<folder>
```

| Folder | What it shows | Run |
| --- | --- | --- |
| [`sqlite-basic`](sqlite-basic/README.md) | Open a database, create a table with the schema builder, insert rows, select them, and read values from a `Row` | `cargo run -p example-sqlite-basic` |
| [`sqlite-filtering-and-sorting`](sqlite-filtering-and-sorting/README.md) | `and_where` (comparison, `in`, `like`, `is null`, `or` groups), `order_by`, `limit` and `offset`, `execute_take_first` and `execute_take_first_or_throw` | `cargo run -p example-sqlite-filtering-and-sorting` |
| [`sqlite-joins`](sqlite-joins/README.md) | Table and column aliases, `inner_join`, `left_join`, `select_all_from`, `group_by` and `having` | `cargo run -p example-sqlite-joins` |
| [`sqlite-insert-update-delete`](sqlite-insert-update-delete/README.md) | Multi-row inserts, `returning`, `update_table`, `delete_from`, and the counts `execute_result` reports | `cargo run -p example-sqlite-insert-update-delete` |
| [`sqlite-from-row`](sqlite-from-row/README.md) | `#[derive(FromRow)]` with `Option`, `rename`, `default`, `try_from`, and `flatten`, and the `_as` execute methods | `cargo run -p example-sqlite-from-row` |
| [`sqlite-transactions`](sqlite-transactions/README.md) | A transaction closure that commits or rolls back, a transaction you end yourself, and a savepoint | `cargo run -p example-sqlite-transactions` |
| [`sqlite-raw-sql`](sqlite-raw-sql/README.md) | `sql::raw`, `AssertSqlSafe`, bound values, and `sql::id`: which to use when | `cargo run -p example-sqlite-raw-sql` |
| [`sqlite-schema-and-introspection`](sqlite-schema-and-introspection/README.md) | `create_table`, `alter_table`, indexes, `drop_table`, and `introspection().get_tables()` | `cargo run -p example-sqlite-schema-and-introspection` |
| [`sqlite-migrations`](sqlite-migrations/README.md) | A `Migrator` over SQL files in `migrations/` and one inline migration: run, `status`, rollback | `cargo run -p example-sqlite-migrations` |
| [`sqlite-embedded-sql-migrations`](sqlite-embedded-sql-migrations/README.md) | `kiseri::migrations!` compiles the SQL files of `migrations/` into the binary, so it needs no files at run time | `cargo run -p example-sqlite-embedded-sql-migrations` |
| [`sqlite-embedded-rust-migrations`](sqlite-embedded-rust-migrations/README.md) | `kiseri::migrations!` over Rust migrations (`up` and `down` with the schema and query builders) and a SQL file in one folder | `cargo run -p example-sqlite-embedded-rust-migrations` |
| [`sqlite-streaming`](sqlite-streaming/README.md) | `stream` and `stream_as` read in chunks, and stopping early | `cargo run -p example-sqlite-streaming` |
| [`sqlite-value-types`](sqlite-value-types/README.md) | JSON, UUID, and date and time values, as stored and as read back | `cargo run -p example-sqlite-value-types` |
| [`cli-migrate-runner`](cli-migrate-runner/README.md) | A migrate runner: the binary `[migrations] runner` in `kiseri.toml` starts so `kiseri migration:run` reaches Rust migrations through `kiseri_cli::run` | `cargo run -p example-cli-migrate-runner -- migration:status` |

The data comes from Harry Potter and Dan Brown's novels. The crates are unreleased, so the examples build against this checkout. There are no Postgres examples yet.

## Layout

Each example is its own small crate, so it can depend on exactly the driver and features it shows:

```text
examples/
  sqlite-basic/        kiseri + kiseri-sqlite
    Cargo.toml
    README.md
    src/main.rs
  sqlite-migrations/   also holds the SQL files under migrations/
  sqlite-embedded-sql-migrations/  adds a build.rs; migrations/ is compiled in
  cli-migrate-runner/  kiseri + kiseri-cli (a binary, not a self-contained demo)
  postgres-wizards/    kiseri + kiseri-postgres (a future Postgres example)
```

- Give each folder a `README.md`: what it shows, the run command, and a short excerpt of the real output.
- Name the folder for what it shows (`sqlite-basic`, `postgres-transactions`), and name the package `example-<folder>`.
- Set `publish = false` (so `cargo publish --workspace` skips it), inherit the workspace fields, and set `[lints] workspace = true`.
- Depend on the Kiseri crates with `kiseri.workspace = true` (add `features = [...]` where the example needs them); the root `[workspace.dependencies]` holds the path to each crate. List only what the example uses.
- The root `Cargo.toml` has `"examples/*"` in `members`, so a new folder is picked up without further wiring.
- Sample data comes from Harry Potter and Dan Brown's novels: a `wizard`, `house`, `spell`, or `artifact` table.
- A Postgres example reads `DATABASE_URL` and expects the database from `compose.yaml` at the repository root.
