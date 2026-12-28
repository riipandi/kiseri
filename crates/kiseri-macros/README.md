# kiseri-macros

The macros behind [Kiseri](https://crates.io/crates/kiseri): turn rows into your own structs, get typed table handles, and embed migrations and seeds in your binary. You use them through the `kiseri` crate, not on their own.

> **Status:** v0.10.0, in early and active development. It is usable, and its tests run against real SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, SQL Server, and ClickHouse databases, but it has not been proven in production yet.

## Install

Do not depend on this crate directly. Turn on the `macros` feature of `kiseri` and use the macros from there:

```sh
cargo add kiseri --features macros
```

## Quick usage

```rust
use kiseri::FromRow;

#[derive(Debug, FromRow)]
struct Wizard {
    first_name: String,
    last_name: String,
    wand: Option<String>,
}

let wizards = db
    .select_from("wizard")
    .select(["first_name", "last_name", "wand"])
    .order_by("first_name")
    .execute_as::<Wizard>()
    .await?;
```

## What you can do

- Decode a row into your own struct by adding a derive. Each field reads the column of the same name, and attributes rename or convert a column. See [running queries into structs](https://riipandi.github.io/kiseri/guide/running-queries/from-row).
- Get typed table and column handles that the builders take in place of names, so a filter with the wrong kind of value does not compile. See [typed queries](https://riipandi.github.io/kiseri/guide/typed-queries).
- Embed a folder of SQL and Rust migrations, and your seeds, into your binary. Add a line to your build script so new files are noticed. See [Rust migrations](https://riipandi.github.io/kiseri/guide/migrations/rust).

## Learn more

- The [Kiseri docs](https://riipandi.github.io/kiseri/), starting with [typed queries](https://riipandi.github.io/kiseri/guide/typed-queries).
- [API reference](https://docs.rs/kiseri-macros) on docs.rs.
- [Examples](https://riipandi.github.io/kiseri/guide/examples): the `sqlite-from-row`, `sqlite-typed-queries`, and embedded migrations examples use these macros.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
