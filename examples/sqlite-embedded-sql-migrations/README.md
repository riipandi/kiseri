# Embedded SQL migrations

SQL migration files compiled into the binary. `kiseri::migrations!("migrations")` reads the `migrations/` folder while the crate builds and turns each `.sql` file into `Migration::sql(name, include_str!(file))`, so the program carries its migrations and needs no files at run time. It then runs them with a `Migrator`: apply to latest, `status`, query the seeded rows, roll back the batch, `status` again. Read [`src/main.rs`](src/main.rs).

```sh
cargo run -p example-sqlite-embedded-sql-migrations
```

Output:

```text
3 applied, batch 1
status:
  00000001_create_house_table Applied
  00000002_create_wizard_table Applied
  00000003_add_wand_column Applied
wizards:
  Harry Potter: Holly and phoenix feather
  Hermione Granger: Vine and dragon heartstring
  Draco Malfoy: no wand yet
  Luna Lovegood: no wand yet
3 rolled back
status:
  00000001_create_house_table Pending
  00000002_create_wizard_table Pending
  00000003_add_wand_column Pending
```

## Why there is a `build.rs`

The `macros` feature of `kiseri` is what provides `migrations!`. Cargo rebuilds the crate when an embedded file changes, but a file added to the folder is invisible to it, because a macro cannot track a folder on stable Rust. [`build.rs`](build.rs) prints `cargo:rerun-if-changed=migrations`, so a new migration always triggers a rebuild. Without it the new file is silently missing.

## How it differs from `sqlite-migrations`

[`sqlite-migrations`](../sqlite-migrations/README.md) calls `read_sql_dir`, which reads the folder when the program runs: the files must be next to the program, and it cannot load Rust migrations. This example reads them at compile time. Move the binary to another directory, or delete `migrations/` after building, and it runs the same. For migrations written in Rust, see [`sqlite-embedded-rust-migrations`](../sqlite-embedded-rust-migrations/README.md).
