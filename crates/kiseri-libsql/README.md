# kiseri-libsql

libSQL driver for [Kiseri](https://crates.io/crates/kiseri), built on [`libsql`](https://crates.io/crates/libsql), for databases hosted on Turso Cloud.

> **Status:** early scaffold. The crate has no API yet and is not published until v0.2.0. See the [project README](https://github.com/riipandi/kiseri#readme) for the roadmap.

## What it will hold

- A driver that will send Kiseri queries to a remote libSQL database (`libsql://` URL and an auth token).
- It uses Kiseri's SQLite compiler, so queries compile to the same SQL as with `kiseri-sqlite`.

For an embedded database file, use [`kiseri-turso`](https://crates.io/crates/kiseri-turso) instead.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
