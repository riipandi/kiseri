<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docsite/brand/logo-wordmark-dark.svg">
    <img src="docsite/brand/logo-wordmark.svg" alt="Kiseri" height="48">
  </picture>
</h1>

A runtime-agnostic, database-agnostic SQL query builder for Rust, with no `unsafe` code of its own. You build queries with method chains, kiseri turns them into a tree, and a dialect compiles that tree to SQL with bound parameters. No ORM, no hidden queries: the SQL you get is the SQL you asked for.

Documentation: <https://riipandi.github.io/kiseri/>. Release notes: <https://riipandi.github.io/kiseri/releases>.

> **Status:** unreleased. In this repository `kiseri` builds select, insert, update, and delete queries, compiles them for SQLite and Postgres, and runs them through `kiseri-sqlite` and `kiseri-postgres`, with transactions, streams, cancellation, and rows decoded into your structs. The crates on crates.io (0.0.0) have no API yet, so depend on a local checkout until v0.1.0 (Cargo cannot fetch this repository as a `git` dependency, because it uses SHA-256 object IDs). The schema builders (`create_table`, `alter_table`, indexes), schema introspection, and the migrator, with SQL and Rust migrations, run on both databases as well. The `kiseri` command runs migrations, seeds, database commands, and one-off queries on both. The Turso and libSQL drivers are not built. `kiseri`, its core, and `kiseri-sqlite` need no async runtime, and the Postgres driver runs on the one you pick (tokio, smol, or your own). Every kiseri crate forbids `unsafe` code, but `kiseri-sqlite` links the C SQLite library through `rusqlite` (bundled), and other dependencies may use `unsafe`. The [roadmap](#roadmap) lists what comes next.

## Crates

| Crate | What it is |
| --- | --- |
| `kiseri` | The query builders, the `Dialect` traits and the default compiler, rows, transactions, and the driver traits; it names no database. The schema builders, schema introspection, and the migrator are in; plugins are planned |
| `kiseri-sqlite` | The SQLite dialect and its driver, on `rusqlite`; the driver needs no async runtime and sits behind the default `driver` feature |
| `kiseri-macros` | `#[derive(FromRow)]`, re-exported by `kiseri`. `migrations!`, which embeds a folder of migrations, is re-exported the same way |
| `kiseri-turso` | Turso driver, on `turso` (Turso's Rust rewrite of SQLite), embedded databases |
| `kiseri-libsql` | libSQL driver, on `libsql`, for remote Turso Cloud databases |
| `kiseri-postgres` | The PostgreSQL dialect and its driver, on `tokio-postgres`, with its own pool and the runtime of your choice (tokio by default, smol behind `runtime-smol`, or your own `Runtime`); the driver sits behind the default `driver` feature |
| `kiseri-cli` | The `kiseri` command: migrations, seeds, and one-off queries |

## Example

This program runs against an in-memory SQLite database: it creates two tables, inserts rows, builds a query with a join, prints the SQL, and prints the rows.

```rust
use kiseri::Kiseri;
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

#[tokio::main(flavor = "current_thread")]
async fn main() -> kiseri::Result<()> {
    let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory()?));

    db.schema()
        .create_table("house")
        .add_column_with("id", "integer", |column| column.primary_key())
        .add_column_with("name", "text", |column| column.not_null())
        .execute()
        .await?;
    db.schema()
        .create_table("wizard")
        .add_column_with("id", "integer", |column| column.primary_key())
        .add_column_with("first_name", "text", |column| column.not_null())
        .add_column_with("last_name", "text", |column| column.not_null())
        .add_column_with("house_id", "integer", |column| column.references("house.id"))
        .execute()
        .await?;

    db.insert_into("house")
        .values([
            [("id", 1.into()), ("name", "Gryffindor".into())],
            [("id", 2.into()), ("name", "Slytherin".into())],
        ])
        .execute()
        .await?;
    db.insert_into("wizard")
        .values([
            [("first_name", "Hermione".into()), ("last_name", "Granger".into()), ("house_id", 1.into())],
            [("first_name", "Harry".into()), ("last_name", "Potter".into()), ("house_id", 1.into())],
            [("first_name", "Draco".into()), ("last_name", "Malfoy".into()), ("house_id", 2.into())],
        ])
        .execute()
        .await?;

    let query = db
        .select_from("wizard as w")
        .inner_join("house as h", "h.id", "w.house_id")
        .select(["w.first_name", "h.name as house"])
        .and_where("h.name", "=", "Gryffindor")
        .order_by("w.first_name");

    println!("{}", query.compile()?.sql);
    for row in query.execute().await? {
        println!("{} ({})", row.get::<String>("first_name")?, row.get::<String>("house")?);
    }
    Ok(())
}
```

It prints the SQL, with the value bound as `?` (`$1` on Postgres), and then the rows:

```text
select "w"."first_name", "h"."name" as "house" from "wizard" as "w" inner join "house" as "h" on "h"."id" = "w"."house_id" where "h"."name" = ? order by "w"."first_name"
Harry (Gryffindor)
Hermione (Gryffindor)
```

To run it, depend on the repository (see the [installation guide](https://riipandi.github.io/kiseri/guide/installation)) and add `tokio` with the `macros` and `rt` features. The SQLite driver itself needs no runtime; `tokio` is only here to run `main`. To compile SQL without a driver (and without building `rusqlite`), depend on `kiseri-sqlite` with `default-features = false` and use `SqliteDialect::compile_only()`.

## Install the CLI

```sh
brew install riipandi/tap/kiseri   # Homebrew (macOS, Linux)
cargo binstall kiseri-cli          # prebuilt binary through cargo-binstall
cargo install kiseri-cli           # build from source
```

Every channel installs the same binary, `kiseri`. Until v0.1.0 the published one only prints its version; build it from a checkout with `cargo install --path crates/kiseri-cli`. The [CLI guide](https://riipandi.github.io/kiseri/guide/cli) lists every command.

## Roadmap

1. The query tree and the SQL compilers, tested against a reference set of expected SQL for SQLite and Postgres. Done in the repository.
2. Running queries: drivers, transactions, and decoding rows into your types. Done in the repository for SQLite and Postgres; Turso and libSQL follow.
3. Schema builders and migrations, from SQL files or from Rust code. Done in the repository for SQLite and Postgres.
4. The `kiseri` command: migrations, seeds, databases, and one-off queries. Done in the repository for SQLite and Postgres.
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
