---
title: Rust migrations
description: Write a migration as a Rust file with async up and down functions, and embed a folder of SQL and Rust migrations into your binary with migrations!.
---

# Rust migrations

A Rust migration is a file named `<version>_<name>.rs` (see [name and order](/guide/migrations#name-and-order)). Use one when a change needs code, such as the [schema builders](/guide/schema) and the query builders in one file. This page covers the file's shape and the `migrations!` macro, which compiles a folder of SQL and Rust migrations into your binary.

## The file

The file defines `up`, and optionally `down`, as async functions with this signature. It gets a `QueryCreator`, the handle that has the query builders and `schema()`, so a migration can create a table and fill it in the same file.

```rust
use kiseri::{QueryCreator, Result};

pub async fn up(db: &QueryCreator) -> Result<()> {
    db.insert_into("house")
        .values([("id", 1.into()), ("name", "Gryffindor".into())])
        .execute()
        .await?;
    db.insert_into("house")
        .values([("id", 2.into()), ("name", "Ravenclaw".into())])
        .execute()
        .await?;
    Ok(())
}

pub async fn down(db: &QueryCreator) -> Result<()> {
    db.delete_from("house").execute().await?;
    Ok(())
}
```

Add `pub const TRANSACTION: bool = false;` to run the migration outside a transaction. A Rust migration without `down` cannot be rolled back.

[Statements that cannot run in a transaction](/guide/migrations/sql#statements-that-cannot-run-in-a-transaction) says when to opt out. The SQL form of `TRANSACTION` is the `-- +kiseri-no-transaction` marker.

## Raw DDL {#raw-ddl}

The schema builders cover tables and indexes, not views. A migration runs what they do not write as a raw statement: [`sql::raw(..).execute(db)`](/guide/query-builder/raw-sql#run-a-statement) sends it as written, on the migration's connection and inside its transaction.

```rust
use kiseri::{QueryCreator, Result, sql};

pub async fn up(db: &QueryCreator) -> Result<()> {
    sql::raw(
        "create view gryffindor as \
         select wizard.first_name, wizard.last_name \
         from wizard inner join house on house.id = wizard.house_id \
         where house.name = 'Gryffindor'",
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn down(db: &QueryCreator) -> Result<()> {
    sql::raw("drop view gryffindor").execute(db).await?;
    Ok(())
}
```

[`sqlite-embedded-rust-migrations`](https://github.com/riipandi/kiseri/tree/main/examples/sqlite-embedded-rust-migrations) runs this migration. A statement the database cannot run inside a transaction needs `pub const TRANSACTION: bool = false;` as above.

## Embed a folder with `migrations!`

`kiseri::migrations!("migrations")` reads the folder when your crate compiles and returns the migrations as a `Vec<Migration>`. It needs the `macros` feature of `kiseri`. Both kinds are embedded, so the binary carries its migrations and needs no files at run time.

```toml
[dependencies]
kiseri = { version = "0.9", features = ["macros"] }
```

The path is relative to the manifest of the crate that calls the macro. A path that leaves the crate, a symlink folder or file, a file name that does not parse, two files with one version, and a Rust file without `up` are compile errors that name the file.

Add this `build.rs` next to `Cargo.toml`. It is required, not optional:

```rust
fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
```

Cargo rebuilds the crate when a file the macro embedded changes, so an edit to an existing migration is always noticed. A file added to the folder is a different matter: tracking a folder from inside a macro is still unstable in Rust, so without the `build.rs` line a new migration does not appear until the crate rebuilds for some other reason. The migration is silently missing, which is why the line is required.

Two runnable examples show this end to end: [`sqlite-embedded-sql-migrations`](https://github.com/riipandi/kiseri/tree/main/examples/sqlite-embedded-sql-migrations) for SQL files and [`sqlite-embedded-rust-migrations`](https://github.com/riipandi/kiseri/tree/main/examples/sqlite-embedded-rust-migrations) for Rust files with a SQL file beside them.

## Where to go next

- [Running migrations](/guide/migrations/running) hands the embedded list to a `Migrator`, or to the `kiseri` command through a runner binary.
- [SQL migrations](/guide/migrations/sql) covers the other kind, which `migrations!` embeds too.
