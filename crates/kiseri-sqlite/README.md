# kiseri-sqlite

SQLite driver for [kiseri](https://crates.io/crates/kiseri), built on [`rusqlite`](https://crates.io/crates/rusqlite).

> **Status:** early scaffold. The crate name is reserved and has no API yet. See the [project README](https://github.com/riipandi/kiseri#readme) for the roadmap.

## What it holds

- A driver that runs kiseri queries against a SQLite file or an in-memory database.
- One connection on a dedicated thread, so the synchronous `rusqlite` calls never block your async runtime.

The SQL itself is compiled by `kiseri`; this crate only executes it.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
