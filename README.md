<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docsite/brand/logo-wordmark-dark.svg">
    <img src="docsite/brand/logo-wordmark.svg" alt="Kiseri" height="48">
  </picture>
</h1>

A SQL query builder for Rust. You build queries with method chains, kiseri turns them into a tree, and a dialect compiles that tree to SQL with bound parameters. No ORM, no hidden queries: the SQL you get is the SQL you asked for.

Documentation: <https://riipandi.github.io/kiseri/>.

> **Status:** unreleased. In this repository `kiseri` builds select, insert, update, and delete queries, compiles them for SQLite and Postgres, and runs them through `kiseri-sqlite` and `kiseri-postgres`, with transactions, streams, cancellation, and rows decoded into your structs. The crates on crates.io (0.0.0) have no API yet, so depend on a local checkout until v0.1.0 (Cargo cannot fetch this repository as a `git` dependency, because it uses SHA-256 object IDs). Schema builders, migrations, the CLI commands, and the Turso and libSQL drivers are not built. The [roadmap](#roadmap) lists what comes next.

## Crates

| Crate | What it is |
| --- | --- |
| `kiseri` | The query builders, the compiler for each dialect (SQLite, Postgres), rows, transactions, and the driver traits. The schema builders, plugins, and migrator are planned |
| `kiseri-sqlite` | SQLite driver, on `rusqlite`; needs no async runtime |
| `kiseri-macros` | `#[derive(FromRow)]`, re-exported by `kiseri`. The `migrations!` macro is planned |
| `kiseri-turso` | Turso driver, on `turso` (Turso's Rust rewrite of SQLite), embedded databases |
| `kiseri-libsql` | libSQL driver, on `libsql`, for remote Turso Cloud databases |
| `kiseri-postgres` | PostgreSQL driver, on `tokio-postgres` with a `deadpool-postgres` pool |
| `kiseri-cli` | The `kiseri` command: migrations, seeds, and one-off queries |

## Example

This program runs against an in-memory SQLite database: it inserts rows, builds a query with a join, prints the SQL, and prints the rows.

```rust
use kiseri::dialect::sqlite::SqliteDialect;
use kiseri::driver::Driver;
use kiseri::operation_node::{RawNode, RootNode};
use kiseri::{CompiledQuery, Kiseri, QueryId};
use kiseri_sqlite::SqliteDriver;

#[tokio::main(flavor = "current_thread")]
async fn main() -> kiseri::Result<()> {
    let driver = SqliteDriver::in_memory()?;
    create_tables(&driver).await?;
    let db = Kiseri::new(SqliteDialect::new(driver));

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
        .where_("h.name", "=", "Gryffindor")
        .order_by("w.first_name");

    println!("{}", query.compile()?.sql);
    for row in query.execute().await? {
        println!("{} ({})", row.get::<String>("first_name")?, row.get::<String>("house")?);
    }
    Ok(())
}

// Kiseri has no schema builders yet, so the tables come from raw statements.
async fn create_tables(driver: &SqliteDriver) -> kiseri::Result<()> {
    let mut connection = driver.acquire_connection().await?;
    for sql in [
        "create table house (id integer primary key, name text not null)",
        "create table wizard (id integer primary key, first_name text not null, last_name text not null, house_id integer references house (id))",
    ] {
        let query = CompiledQuery {
            sql: sql.to_owned(),
            parameters: Vec::new(),
            query: RootNode::Raw(RawNode::new(sql, Vec::new())),
            query_id: QueryId::new(),
        };
        connection.execute_query(&query).await?;
    }
    driver.release_connection(connection).await
}
```

It prints the SQL, with the value bound as `?` (`$1` on Postgres), and then the rows:

```text
select "w"."first_name", "h"."name" as "house" from "wizard" as "w" inner join "house" as "h" on "h"."id" = "w"."house_id" where "h"."name" = ? order by "w"."first_name"
Harry (Gryffindor)
Hermione (Gryffindor)
```

To run it, depend on the repository (see the [installation guide](https://riipandi.github.io/kiseri/guide/installation)) and add `tokio` with the `macros` and `rt` features. The SQLite driver itself needs no runtime; `tokio` is only here to run `main`.

## Install the CLI

```sh
brew install riipandi/tap/kiseri   # Homebrew (macOS, Linux)
cargo binstall kiseri-cli          # prebuilt binary through cargo-binstall
cargo install kiseri-cli           # build from source
```

Every channel installs the same binary, `kiseri`.

## Roadmap

1. The query tree and the SQL compilers, tested against a reference set of expected SQL for SQLite and Postgres. Done in the repository.
2. Running queries: drivers, transactions, and decoding rows into your types. Done in the repository for SQLite and Postgres; Turso and libSQL follow.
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
