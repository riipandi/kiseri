# Examples

Runnable programs that show Kiseri against a real database. Every example lives here, one crate per folder; no crate has an `examples/` folder of its own. The SQLite examples are self-contained: each opens an in-memory database, builds its own tables, and prints what it does. The Postgres example reads `DATABASE_URL` and prints a skip line without it. Run one from anywhere in the repository:

```sh
cargo run -p example-<folder>
```

The groups go from basic to advanced. The same list, with the same descriptions, is on the [Examples page](https://riipandi.github.io/kiseri/guide/examples) of the website; change both together. `cli-migrate-runner` takes a command: `cargo run -p example-cli-migrate-runner -- migration:status`.

## Getting started

| Folder | What it shows | Database |
| --- | --- | --- |
| [`sqlite-basic`](sqlite-basic/README.md) | Open a database, create a table, insert rows, select them, and read values from a `Row`. | SQLite |
| [`postgres-basic`](postgres-basic/README.md) | Connect to Postgres, then create a table, insert rows, and select them into a struct inside one transaction. It prints a skip line without `DATABASE_URL`. | Postgres |

## Queries

| Folder | What it shows | Database |
| --- | --- | --- |
| [`sqlite-filtering-and-sorting`](sqlite-filtering-and-sorting/README.md) | Filter with `and_where`, sort, page with `limit` and `offset`, and fetch a single row. | SQLite |
| [`sqlite-joins`](sqlite-joins/README.md) | Join tables with aliases, keep unmatched rows with a left join, and group with `having`. | SQLite |
| [`sqlite-insert-update-delete`](sqlite-insert-update-delete/README.md) | Write rows, get generated values back with `returning`, and read the counts a write reports. | SQLite |
| [`sqlite-raw-sql`](sqlite-raw-sql/README.md) | Choose the right way to write raw SQL, bind or quote anything that comes from outside, and run a whole statement with `execute`. | SQLite |

## Rows and types

| Folder | What it shows | Database |
| --- | --- | --- |
| [`sqlite-from-row`](sqlite-from-row/README.md) | Decode rows into your own structs with `#[derive(FromRow)]` and its field attributes. | SQLite |
| [`sqlite-typed-queries`](sqlite-typed-queries/README.md) | Query through `#[derive(Table)]` handles that check a filter's value type, join over them, and insert and update through the generated structs. | SQLite |
| [`sqlite-value-types`](sqlite-value-types/README.md) | Store JSON, UUID, and date and time values, and read them back as Rust types. | SQLite |

## Transactions and streaming

| Folder | What it shows | Database |
| --- | --- | --- |
| [`sqlite-transactions`](sqlite-transactions/README.md) | Commit or roll back in a closure, or end a transaction yourself and use a savepoint. | SQLite |
| [`sqlite-streaming`](sqlite-streaming/README.md) | Read a large result in chunks with `stream`, and stop early. | SQLite |

## Schema and migrations

| Folder | What it shows | Database |
| --- | --- | --- |
| [`sqlite-schema-and-introspection`](sqlite-schema-and-introspection/README.md) | Create, alter, and drop tables and indexes, then read the schema back. | SQLite |
| [`sqlite-migrations`](sqlite-migrations/README.md) | Run SQL migration files and one inline migration, check `status`, and roll back a batch. | SQLite |
| [`sqlite-embedded-sql-migrations`](sqlite-embedded-sql-migrations/README.md) | Compile SQL migrations into the binary with `migrations!`, so it needs no files at run time. | SQLite |
| [`sqlite-embedded-rust-migrations`](sqlite-embedded-rust-migrations/README.md) | Embed Rust migrations, one of them running raw DDL, and a SQL file from one folder with `migrations!`. | SQLite |

## Tooling

| Folder | What it shows | Database |
| --- | --- | --- |
| [`cli-migrate-runner`](cli-migrate-runner/README.md) | A `migrate` binary that lets `kiseri migration:run` and `kiseri seed:run` reach Rust migrations and seeds through a runner. | None |

The data comes from Harry Potter and Dan Brown's novels. The crates are unreleased, so the examples build against this checkout.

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
  postgres-basic/      kiseri + kiseri-postgres (reads DATABASE_URL)
```

- Give each folder a `README.md`: what it shows, the run command, and a short excerpt of the real output.
- Name the folder `<database>-<topic>` (`sqlite-basic`, `postgres-transactions`), and name the package `example-<folder>`.
- List the example in the table above and on the website's Examples page (`docsite/docs/0.x/en/guide/examples.md`), in the same group with the same description (`CONTRIBUTING.md`, "Adding an example").
- Set `publish = false` (so `cargo publish --workspace` skips it), inherit the workspace fields, and set `[lints] workspace = true`.
- Depend on the Kiseri crates with `kiseri.workspace = true` (add `features = [...]` where the example needs them); the root `[workspace.dependencies]` holds the path to each crate. List only what the example uses.
- The root `Cargo.toml` has `"examples/*"` in `members`, so a new folder is picked up without further wiring.
- Sample data comes from Harry Potter and Dan Brown's novels: a `wizard`, `house`, `spell`, or `artifact` table.
- A Postgres example reads `DATABASE_URL` and expects the database from `compose.yaml` at the repository root.
