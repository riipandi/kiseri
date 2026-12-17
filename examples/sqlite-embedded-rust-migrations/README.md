# Embedded Rust migrations

Migrations written in Rust, compiled into the binary. `kiseri::migrations!("migrations")` mounts each `.rs` file in the folder as a module and wraps its `up` and `down` into migration functions. Here, one file creates a table with the schema builder (with a `down`), one inserts rows with the query builder, one creates a view with a raw statement (`sql::raw(..).execute(db)`, since the schema builders have no view), and a `.sql` file sits in the same folder, since the macro embeds both kinds. Read [`src/main.rs`](src/main.rs) and the files in [`migrations/`](migrations).

```sh
cargo run -p example-sqlite-embedded-rust-migrations
```

Output:

```text
migrate to latest:
  ran 00000001_create_house_table (Up)
  ran 00000002_seed_houses (Up)
  ran 00000003_create_wizard_table (Up)
  ran 00000004_create_gryffindor_view (Up)
4 applied, batch 1
houses:
  Gryffindor
  Slytherin
  Hufflepuff
  Ravenclaw
wizards: 3
gryffindor view:
  Harry Potter
  Hermione Granger
rollback batch:
  ran 00000004_create_gryffindor_view (Down)
  ran 00000003_create_wizard_table (Down)
  ran 00000002_seed_houses (Down)
  ran 00000001_create_house_table (Down)
4 rolled back
tables left: 0
```

## The shape of a Rust migration

A file defines `pub async fn up(db: &kiseri::QueryCreator) -> kiseri::Result<()>`, and optionally a `down` with the same signature and `pub const TRANSACTION: bool = false;` to run outside a transaction. Without a `down`, the migration cannot be rolled back. The functions are plain async code against `db`: `db.schema()` for DDL, `db.insert_into(..)` and the other builders for data, and `sql::raw(..).execute(db)` for a statement no builder writes.

## Why there is a `build.rs`

The `macros` feature of `kiseri` is what provides `migrations!`. Cargo rebuilds the crate when an embedded file changes, but a file added to the folder is invisible to it, because a macro cannot track a folder on stable Rust. [`build.rs`](build.rs) prints `cargo:rerun-if-changed=migrations`, so a new migration always triggers a rebuild. Without it the new file is silently missing.

## How it differs from `sqlite-migrations`

[`sqlite-migrations`](../sqlite-migrations/README.md) calls `read_sql_dir`, which reads SQL files when the program runs and rejects an `.rs` file, since compiled code cannot load Rust at run time. This example reads the folder at compile time, so the migrations, Rust included, travel inside the binary. For SQL files only, see [`sqlite-embedded-sql-migrations`](../sqlite-embedded-sql-migrations/README.md).
