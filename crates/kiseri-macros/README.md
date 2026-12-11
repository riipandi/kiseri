# kiseri-macros

Procedural macros for [kiseri](https://crates.io/crates/kiseri).

> **Status:** early scaffold. The crate name is reserved and has no API yet. See the [project README](https://github.com/riipandi/kiseri#readme) for the roadmap.

## What it holds

- `#[derive(FromRow)]`, which decodes a query row into your struct.
- `migrations!("migrations")`, which embeds a folder of Rust migrations into your binary at compile time.

You do not depend on this crate directly. Turn on the `derive` feature of `kiseri` and use the macros from there.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
