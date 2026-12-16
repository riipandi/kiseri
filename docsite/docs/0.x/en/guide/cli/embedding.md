---
title: Embedding and features
description: Take the kiseri commands into your own CLI with the kiseri-cli crate, and build the binary with only the SQLite or the Postgres driver.
---

# Embedding and features

:::warning Unreleased
The `kiseri-cli` crate works in the repository on SQLite and Postgres. Nothing is released yet, and names and flags can change before v0.1.0. [The `kiseri` command](/guide/cli) says how to build the binary from a checkout.
:::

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
                let db = context.connect()?;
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

`GlobalArgs` adds `-c`, `-D` (`--dir`), `--env-file`, and `--database-url`. `Context::resolve` finds the config, the `.env`, and the URL exactly as `kiseri` does, and `context.connect()` opens the database for your own commands. `execute` runs a command with the same output and [confirmation](/guide/cli/database#the-confirmation-on-destructive-commands) as `kiseri`. `Command` also has `Database`, `Sql`, `Init`, and `Completions` variants if you want those too.

`execute` reads the `.sql` files of the migrations and seeds folders, and it fails on an `.rs` file. A project with Rust migrations or [Rust seeds](/guide/cli/seeds#rust-seeds) uses [`kiseri_cli::run`](/guide/cli/migrations#rust-migrations) instead, which embeds them.

## Cargo features

`kiseri-cli` has two features, both on by default:

| Feature | Adds |
| --- | --- |
| `postgres` | The Postgres driver, and the `postgres://` and `postgresql://` URLs |
| `sqlite` | The SQLite driver, and the `sqlite:` URLs |

A build with one feature left out does not compile that driver, and a URL for it fails naming the feature:

```text
error: this URL needs the SQLite driver, which this build leaves out; enable the `sqlite` feature of kiseri-cli
```

To keep one driver in your own binary, depend on `kiseri-cli` with `default-features = false, features = ["sqlite"]`. The `kiseri` binary of a release has both.
