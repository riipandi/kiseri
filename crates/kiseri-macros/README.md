# kiseri-macros

Procedural macros for [Kiseri](https://crates.io/crates/kiseri).

> **Status:** early. `#[derive(FromRow)]`, `#[derive(Table)]`, `migrations!`, and `seeds!` work. See the [project README](https://github.com/riipandi/kiseri#readme) for the roadmap.

## What it holds

- `#[derive(FromRow)]`, which decodes a query row into a struct with named fields. It reads each field from the column of the same name, and `#[kiseri(...)]` attributes change that: `rename_all` on the struct, and `rename`, `default`, `flatten`, `try_from`, and `json` on a field.
- `#[derive(Table)]`, which gives a struct typed table and column handles (`Wizard::TABLE`, `Wizard::FIRST_NAME`) that the builders take in place of a name, and implements `FromRow` too (do not derive both). `#[kiseri(table = "..", schema = "..")]` on the struct sets the table; the field attributes are those of `FromRow`.
- `migrations!("migrations")`, which embeds a folder of SQL and Rust migrations into your binary at compile time. Add `println!("cargo:rerun-if-changed=migrations");` to your `build.rs`, so a migration file you add is noticed.
- `seeds!("seeds")`, the same for seeds: it embeds a folder of SQL and Rust seeds in file name order, for `kiseri_cli::run(migrations, seeds)`. Add `println!("cargo:rerun-if-changed=seeds");` to your `build.rs` too.

You do not depend on this crate directly. Turn on the `macros` feature of `kiseri` and use the macros from there.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
