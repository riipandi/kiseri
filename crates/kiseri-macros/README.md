# kiseri-macros

Procedural macros for [Kiseri](https://crates.io/crates/kiseri).

> **Status:** v0.1.0, the first release, in early and active development. It is usable, and its tests run against real SQLite and Postgres databases, but it has not been proven in production yet.

## Install

Do not depend on this crate directly. Turn on the `macros` feature of `kiseri` and use the macros from there:

```sh
cargo add kiseri --features macros
```

## What it holds

- `#[derive(FromRow)]` decodes a query row into a struct with named fields. It reads each field from the column of the same name, and `#[kiseri(...)]` attributes change that: `rename_all` on the struct, and `rename`, `default`, `flatten`, `try_from`, and `json` on a field.
- `#[derive(Table)]` gives a struct typed table and column handles (`Wizard::TABLE`, `Wizard::FIRST_NAME`) that the builders take in place of a name, and implements `FromRow` too, so do not derive both. `#[kiseri(table = "..", schema = "..")]` on the struct sets the table. The field attributes are those of `FromRow` plus `generated`, `db_default`, and `updatable`. For a struct named `Wizard` it also writes `NewWizard`, a row to insert, and `WizardPatch`, the columns of an update to change.
- `migrations!("migrations")` embeds a folder of SQL and Rust migrations into your binary at compile time. Add `println!("cargo:rerun-if-changed=migrations");` to your `build.rs`, so a migration file you add is noticed.
- `seeds!("seeds")` does the same for seeds, in file name order, for `kiseri_cli::run(migrations, seeds)`. Add `println!("cargo:rerun-if-changed=seeds");` to your `build.rs` too.

## Documentation

- [Typed queries](https://riipandi.github.io/kiseri/guide/typed-queries) and [Rust migrations](https://riipandi.github.io/kiseri/guide/migrations/rust) in the guide.
- [API reference](https://docs.rs/kiseri-macros).

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
