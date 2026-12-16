---
title: Seeds
description: "Write and run seed files with seed:create and seed:run, and how a seed is read and applied."
---

# Seeds

:::warning Unreleased
The seed commands work in the repository on SQLite and Postgres. Nothing is released yet, and names and flags can change before v0.1.0. [The `kiseri` command](/guide/cli) says how to build the binary from a checkout.
:::

## seed:create

`kiseri seed:create <name> [--rust]` writes `<name>.sql` in the seeds folder, creating the folder if needed. The name is snake case, as for a migration. A seed has no version prefix, because seeds run in name order. The file starts with two comment lines and is never overwritten. `--rust` writes a `.rs` file in place of a `.sql` file; see [Rust seeds](#rust-seeds).

## seed:run

`kiseri seed:run [--only <name>]` runs every seed of the seeds folder, sorted by file name: the `.sql` files, and the `.rs` files through [your own binary](#rust-seeds).

A seed has no markers: the whole file is the script. Statements are split as in a migration's up section, so `-- +kiseri-statement-begin` and `-- +kiseri-statement-end` keep a function body in one statement. The `-- +kiseri-up`, `-- +kiseri-down`, and `-- +kiseri-no-transaction` markers are an error in a seed.

Each seed runs in its own transaction. The first failing statement (or, for a Rust seed, the first error) rolls that seed back and stops the run; seeds before it stay applied.

```text
seeded  sort_houses  (0 ms)
```

On a failure, stderr gets `failed  <name>  (rolled back)` and then the `error:` line. Without any seed files the command prints `no seeds to run`.

Every seed is read and split before the first one runs, so a file that does not parse stops the command with nothing changed. `--only` takes the file name with or without `.sql`, and fails when no seed has that name. `--only` takes the file name with or without its extension. Nothing records that a seed ran, so write each one to be safe to run again.

## Rust seeds

A seed that needs more than statements (rows built in a loop, a lookup before an insert) can be a Rust file in the seeds folder, beside the SQL ones. It defines one function, `seed`, and runs in a transaction of its own like a SQL seed. `kiseri seed:create b_first_years --rust` writes the file with an empty `seed`, and you fill it in:

```rust
// seeds/b_first_years.rs
use kiseri::{QueryCreator, Result};

pub async fn seed(db: &QueryCreator) -> Result<()> {
    for (name, house_id) in [("Harry", 1), ("Hermione", 1), ("Luna", 2)] {
        db.insert_into("wizard")
            .values([("first_name", name.into()), ("house_id", house_id.into())])
            .execute()
            .await?;
    }
    Ok(())
}
```

The `kiseri` binary cannot load Rust code, so, as for [Rust migrations](/guide/cli/migrations#rust-migrations), your project builds its own binary and `kiseri` hands the command to it. When the seeds folder holds a `.rs` file, `seed:run` and the `--seed` flags of `migration:run` and `migration:fresh` start `[migrations] runner` and exit with its exit code. A seeds folder with only `.sql` files stays with the `kiseri` binary, whatever the migrations folder holds. Without a `runner` the command fails before it connects and names the key:

```text
error: /home/harry/hogwarts/seeds holds Rust seeds, which the `kiseri` binary cannot run; set `runner` under `[migrations]` in kiseri.toml to the command that runs your binary, such as `runner = "cargo run --bin migrate --"`
```

The binary embeds the folder with `seeds!` and hands the list to `kiseri_cli::run`, beside the migrations (pass `Vec::new()` when you have no seeds). `seeds!` needs the `macros` feature of `kiseri`, and, like `migrations!`, a `build.rs` that tells Cargo to watch the folder, since a macro cannot see a file you add:

```rust
// src/bin/migrate.rs
use std::process::ExitCode;

fn main() -> ExitCode {
    kiseri_cli::run(kiseri::migrations!("migrations"), kiseri::seeds!("seeds"))
}
```

```rust
// build.rs
fn main() {
    println!("cargo:rerun-if-changed=migrations");
    println!("cargo:rerun-if-changed=seeds");
}
```

```toml
[migrations]
runner = "cargo run --quiet --bin migrate --"
```

With a `seeds` folder that holds `a_houses.sql` and `b_first_years.rs`, `kiseri` reaches both, in file name order:

```text
$ kiseri migration:run --seed
migrated  00000001_create_house_table  (0 ms)
migrated  00000002_create_wizard_table  (0 ms)
seeded  a_houses  (0 ms)
seeded  b_first_years  (0 ms)
```

A Rust seed that fails prints `failed  <name>  (rolled back)` and the error, and the seeds after it do not run. `seeds!` reports a Rust file without a `pub async fn seed(db: &kiseri::QueryCreator) -> kiseri::Result<()>`, an unreadable file, and a `.sql` and an `.rs` file of one name as compile errors that name the file.

An application can run its seeds without the CLI: `seeds!` returns a `Vec<kiseri::migration::Seed>`, and `seed.run(&db).await` runs one in its transaction. `Seed::validate` checks that a SQL seed parses before anything runs.
