# kiseri-turso

Turso driver for [Kiseri](https://crates.io/crates/kiseri), built on [`turso`](https://crates.io/crates/turso), Turso's Rust rewrite of SQLite.

> **Status:** early scaffold. The crate has no API yet and is not published until v0.2.0. See the [project README](https://github.com/riipandi/kiseri#readme) for the roadmap.

## What it will hold

- A driver that will run Kiseri queries against an embedded Turso database.
- It will use Kiseri's SQLite compiler, so queries compile to the same SQL as with `kiseri-sqlite`.

The `turso` crate is still in beta, and support for remote Turso Cloud databases is limited.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
