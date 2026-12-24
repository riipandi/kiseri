---
title: Embedding and features
description: Take the kiseri commands into your own CLI with the kiseri-cli crate, and build the binary with only the driver you need.
---

# Embedding and features

## Embedding the commands in your own CLI

`kiseri-cli` is a library as well as a binary. The command groups are clap types, so your own command line can take them beside its own commands. Add `kiseri-cli`, `clap` with the `derive` feature, and `tokio`:

```rust
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use kiseri_cli::{Command, Context, GlobalArgs, MigrationCommand, SeedCommand, execute};

#[derive(Parser)]
#[command(name = "hogwarts", about = "The Hogwarts registry")]
struct App {
    #[command(flatten)]
    global: GlobalArgs,

    #[command(subcommand)]
    command: AppCommand,
}

#[derive(Subcommand)]
enum AppCommand {
    #[command(flatten)]
    Migration(MigrationCommand),
    #[command(flatten)]
    Seed(SeedCommand),
    /// Count the wizards
    Roster,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let app = App::parse();
    let result = async {
        let context = Context::resolve(&app.global)?;
        match app.command {
            AppCommand::Migration(command) => execute(&Command::Migration(command), &context).await,
            AppCommand::Seed(command) => execute(&Command::Seed(command), &context).await,
            AppCommand::Roster => {
                let db = context.connect().await?;
                let wizards = db.select_from("wizard").select_all().execute().await?;
                println!("{} wizards", wizards.len());
                Ok(())
            }
        }
    }
    .await;
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(error.exit_code())
        }
    }
}
```

`GlobalArgs` adds `-c`, `-D` (`--dir`), `--env-file`, and `--database-url`. `Context::resolve` finds the config, the `.env`, and the URL exactly as `kiseri` does, and `context.connect().await` opens the database for your own commands, and on a `mysql://` or `mariadb://` URL it reads from the server whether it is MySQL or MariaDB. `execute` runs a command with the same output and [confirmation](/guide/cli/database#the-confirmation-on-destructive-commands) as `kiseri`. `Command` also has `Database`, `Sql`, `Init`, and `Completions` variants if you want those too.

`execute` reads the `.sql` files of the migrations and seeds folders, and it fails on an `.rs` file. A project with Rust migrations or [Rust seeds](/guide/cli/seeds#rust-seeds) uses [`kiseri_cli::run`](/guide/cli/migrations#rust-migrations) instead, which embeds them.

## Cargo features

`kiseri-cli` has eight features. `mssql`, `mysql`, `postgres`, and `sqlite` are on by default; `turso`, `libsql`, `duckdb`, and `clickhouse` are off:

| Feature | Adds |
| --- | --- |
| `mssql` | The SQL Server driver, with TLS, and the `mssql://` URLs. Its TLS builds a C library, so the build needs a C compiler |
| `mysql` | The MySQL and MariaDB driver, with TLS, and the `mysql://` and `mariadb://` URLs |
| `postgres` | The Postgres driver, with TLS, and the `postgres://` and `postgresql://` URLs |
| `sqlite` | The SQLite driver, and the `sqlite:` URLs |
| `turso` | The Turso driver, and the `turso:` URLs |
| `libsql` | The libSQL driver, and the `http://` URLs of a libSQL server |
| `duckdb` | The DuckDB driver, with a bundled DuckDB, and the `duckdb:` URLs. The engine adds minutes to the build and tens of megabytes to the binary |
| `clickhouse` | The ClickHouse driver, with TLS, and the `clickhouse://` and `clickhouses://` URLs |

A build with one feature left out does not compile that driver, and a URL for it fails naming the feature:

```text
error: this URL needs the SQLite driver, which this build leaves out; enable the `sqlite` feature of kiseri-cli
```

To keep one driver in your own binary, depend on `kiseri-cli` with `default-features = false, features = ["sqlite"]`. The `kiseri` binary of a release has six of them: it leaves out `duckdb` and `clickhouse`.
