<h1 align="center">
  <img src="docsite/brand/logo-wordmark-any.svg" alt="Kiseri" height="48">
</h1>

<p align="center">
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/rust-v1.90-orange.svg?logo=rust" alt="Rust 1.90 or later"></a>
  <a href="https://github.com/riipandi/kiseri/releases"><img src="https://img.shields.io/github/v/release/riipandi/kiseri?logo=github" alt="Release"></a>
  <a href="https://github.com/riipandi/kiseri/actions/workflows/ci-rust.yml"><img src="https://github.com/riipandi/kiseri/actions/workflows/ci-rust.yml/badge.svg" alt="CI - Rust"></a>
  <a href="https://github.com/riipandi/kiseri/actions/workflows/docsite.yml"><img src="https://github.com/riipandi/kiseri/actions/workflows/docsite.yml/badge.svg" alt="Docsite"></a>
  <a href="#license"><img src="https://img.shields.io/badge/license-MIT%20or%20Apache--2.0-blue.svg" alt="License: MIT or Apache-2.0"></a>
  <a href="https://github.com/riipandi/kiseri/graphs/contributors"><img src="https://img.shields.io/badge/Contributions-welcome-gray.svg" alt="Contributions welcome"></a>
</p>

A runtime-agnostic, database-agnostic SQL query builder for Rust. You chain methods, Kiseri compiles them to SQL with bound parameters, and runs it on SQLite, Postgres, Turso, libSQL, MySQL, MariaDB, DuckDB, SQL Server, or ClickHouse. No ORM, no hidden queries: the SQL you get is the SQL you asked for.

> [!WARNING]
> Kiseri is in early, active development. v0.10.0 is usable, and its test suite runs against real SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, SQL Server, and ClickHouse databases, but it has not been proven in production yet. There is no backward compatibility before 1.0: a release that changes the API raises the minor number and removes the old API, so read the [release notes][releases] before you update. The [installation guide][installation] shows how to add it, and [Limitations][limitations] lists what it does not do yet.

## Why Kiseri

- **See the SQL.** Every query compiles to the exact SQL and parameters it will send, before anything runs.
- **One API, many databases.** The same chain compiles for SQLite, Postgres, Turso, libSQL, MySQL, MariaDB, DuckDB, SQL Server, and ClickHouse.
- **Safe by default.** Values are always bound, identifiers are always quoted, and raw SQL has to say so.
- **Your runtime.** The core and the SQLite, Turso, and DuckDB drivers need no async runtime; the Postgres driver runs on tokio, smol, or your own, and the libSQL, MySQL (MySQL and MariaDB), SQL Server, and ClickHouse drivers on tokio.
- **Batteries for the schema.** Schema builders, migrations from SQL or Rust, and a `kiseri` command for the terminal.

## Get started

- [Introduction][introduction]: what Kiseri is, with a first query.
- [Installation][installation]: the crates, their features, and the CLI.
- [Query builder][query-builder]: how a chain becomes SQL.
- [Examples][examples]: sixteen small programs you can run from a checkout.
- [Release notes][releases] and [Roadmap][roadmap]: what changed, and what comes next.

Questions and ideas are welcome in [issues](https://github.com/riipandi/kiseri/issues). [Contributing][contributing] explains how to build, test, and send a change.

## Acknowledgements

Kiseri builds on ideas from these open-source projects:

- **[Kysely](https://github.com/kysely-org/kysely)** by Sami Koskimäki and contributors (MIT): the design reference, from the query tree compiled per dialect and the builder method names to plugins, the migrator, and introspection.
- **[SQLx](https://github.com/transact-rs/sqlx)** (MIT or Apache-2.0): the attributes of `#[derive(FromRow)]`, `AssertSqlSafe` for raw SQL, and migrations embedded at compile time.
- **[SeaQuery](https://github.com/SeaQL/sea-query)** (MIT or Apache-2.0): `and_where` as the filter method, since `where` is a Rust keyword.
- **[Laravel for Rust](https://github.com/laravel/rust-framework)** (MIT): namespaced CLI commands such as `migration:run`, migration batches that roll back together, and a per-migration transaction switch.

## License

Contributions are welcome and encouraged. I dual-license Kiseri under MIT and Apache 2.0 for maximum flexibility and compatibility with the various licenses of the database drivers it binds to.

Licensed under either of [Apache License 2.0][license-apache] or [MIT license][license-mit] at your option. Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this project by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.

Copyrights in this project are retained by their contributors. See the [LICENSE-APACHE](./LICENSE-APACHE) and [LICENSE-MIT](./LICENSE-MIT) files for more information.

---

<sub>🤫 Psst! If you like my work you can support me via [GitHub sponsors](https://github.com/sponsors/riipandi).</sub>

[![CreatorBadge](https://badgen.net/badge/icon/Aris%20Ripandi?label=Made+by&color=black&labelColor=black)](https://x.com/intent/follow?screen_name=riipandi)

<!-- References -->

[introduction]: https://riipandi.github.io/kiseri/guide/introduction
[installation]: https://riipandi.github.io/kiseri/guide/installation
[query-builder]: https://riipandi.github.io/kiseri/guide/query-builder
[examples]: https://riipandi.github.io/kiseri/guide/examples
[limitations]: https://riipandi.github.io/kiseri/guide/limitations
[contributing]: https://riipandi.github.io/kiseri/guide/contributing
[releases]: https://riipandi.github.io/kiseri/releases
[roadmap]: https://riipandi.github.io/kiseri/guide/roadmap
[license-apache]: https://www.tldrlegal.com/license/apache-license-2-0-apache-2-0
[license-mit]: https://www.tldrlegal.com/license/mit-license
