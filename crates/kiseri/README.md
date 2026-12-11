# kiseri

A dialect-aware SQL query builder for Rust. You build queries with method chains, kiseri turns them into a tree, and a dialect compiles that tree to SQL with bound parameters.

> **Status:** early scaffold. The crate name is reserved and has no API yet. See the [project README](https://github.com/riipandi/kiseri#readme) for the roadmap.

## What it holds

- The query builders (`select_from`, `insert_into`, `update_table`, `delete_from`) and the schema builders.
- The SQL compilers for SQLite and PostgreSQL, the plugins that rewrite a query before it compiles, and the migrator.
- The traits a database driver implements. This crate talks to no database by itself.

## Drivers

Add one driver crate next to `kiseri`:

| Database | Crate |
| --- | --- |
| SQLite | [`kiseri-sqlite`](https://crates.io/crates/kiseri-sqlite) |
| Turso (embedded) | [`kiseri-turso`](https://crates.io/crates/kiseri-turso) |
| Turso Cloud (remote) | [`kiseri-libsql`](https://crates.io/crates/kiseri-libsql) |
| PostgreSQL | [`kiseri-postgres`](https://crates.io/crates/kiseri-postgres) |

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
