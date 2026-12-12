<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docsite/brand/logo-wordmark-dark.svg">
    <img src="docsite/brand/logo-wordmark.svg" alt="Kiseri" height="48">
  </picture>
</h1>

A SQL query builder for Rust. You build queries with method chains, kiseri turns them into a tree, and a dialect compiles that tree to SQL with bound parameters. No ORM, no hidden queries: the SQL you get is the SQL you asked for.

Documentation: <https://riipandi.github.io/kiseri/>.

> **Status:** early scaffold. The crates are published names with no API yet. The [roadmap](#roadmap) lists what comes first.

## Crates

| Crate | What it is |
| --- | --- |
| `kiseri` | The query and schema builders, the compiler for each dialect (SQLite, Postgres), plugins, and the migrator |
| `kiseri-sqlite` | SQLite driver, on `rusqlite` |
| `kiseri-macros` | `#[derive(FromRow)]` and the `migrations!` macro, re-exported by `kiseri` |
| `kiseri-turso` | Turso driver, on `turso` (Turso's Rust rewrite of SQLite), embedded databases |
| `kiseri-libsql` | libSQL driver, on `libsql`, for remote Turso Cloud databases |
| `kiseri-postgres` | PostgreSQL driver, on `tokio-postgres` |
| `kiseri-cli` | The `kiseri` command: migrations, seeds, and one-off queries |

## Planned API

This is the shape the API is aiming for. None of it compiles yet.

```rust
let wizards = db
    .select_from("wizard as w")
    .inner_join("house as h", "h.id", "w.house_id")
    .select(["w.first_name", "h.name as house"])
    .where_("h.name", "=", "Gryffindor")
    .order_by("w.first_name")
    .execute()
    .await?;
```

## Install the CLI

```sh
brew install riipandi/tap/kiseri   # Homebrew (macOS, Linux)
cargo binstall kiseri-cli          # prebuilt binary through cargo-binstall
cargo install kiseri-cli           # build from source
```

Every channel installs the same binary, `kiseri`.

## Roadmap

1. The query tree and the SQL compilers, tested against a reference set of expected SQL for SQLite and Postgres.
2. Running queries: drivers, transactions, and decoding rows into your types.
3. Schema builders and migrations, from SQL files or from Rust code.
4. The `kiseri` command.
5. Wider query surface: CTEs, `on_conflict`, window functions, JSON helpers, plugins.
6. An optional typed layer, generated from your database schema.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## Acknowledgements

Kiseri's design is inspired by [Kysely](https://github.com/kysely-org/kysely) by Sami Koskimäki and contributors (MIT). It also borrows ideas from [SQLx](https://github.com/transact-rs/sqlx) and [Laravel for Rust](https://github.com/laravel/rust-framework).

## License

Licensed under either of [Apache License 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this project by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.

Copyrights in this project are retained by their contributors.
