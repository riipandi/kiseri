# kiseri-postgres

PostgreSQL driver for [kiseri](https://crates.io/crates/kiseri), built on [`tokio-postgres`](https://crates.io/crates/tokio-postgres).

> **Status:** early scaffold. The crate name is reserved and has no API yet. See the [project README](https://github.com/riipandi/kiseri#readme) for the roadmap.

## What it holds

- A driver that runs kiseri queries against PostgreSQL through a connection pool.
- Streaming results with cursors, and a migration lock on a Postgres advisory lock so two deploys never migrate at once.

The SQL itself is compiled by `kiseri`; this crate only executes it.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
