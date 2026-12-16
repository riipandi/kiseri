---
title: Embedding dan feature
description: Masukkan perintah kiseri ke CLI-mu sendiri dengan crate kiseri-cli, dan bangun binary hanya dengan driver SQLite atau Postgres.
---

# Embedding dan feature

:::warning Belum dirilis
Crate `kiseri-cli` sudah jalan di repositori, di SQLite dan Postgres. Belum ada yang dirilis, dan nama serta flag bisa berubah sebelum v0.1.0. [Perintah `kiseri`](/guide/cli) menjelaskan cara membangun binary dari checkout.
:::

## Memasukkan perintah ke CLI-mu sendiri

`kiseri-cli` adalah library sekaligus binary. Grup perintahnya adalah type clap, jadi command line-mu sendiri bisa menerimanya di samping perintahnya sendiri. Tambahkan `kiseri-cli`, `clap` dengan feature `derive`, dan `tokio`:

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

`GlobalArgs` menambahkan `-c`, `-D` (`--dir`), `--env-file`, dan `--database-url`. `Context::resolve` menemukan config, `.env`, dan URL persis seperti `kiseri`, dan `context.connect()` membuka database untuk perintahmu sendiri. `execute` menjalankan perintah dengan output dan [konfirmasi](/guide/cli/database#the-confirmation-on-destructive-commands) yang sama seperti `kiseri`. `Command` juga punya varian `Database`, `Sql`, `Init`, dan `Completions` kalau kamu menginginkannya.

`execute` membaca file `.sql` di folder migration dan seed, dan gagal pada file `.rs`. Proyek dengan migration Rust atau [seed Rust](/guide/cli/seeds#rust-seeds) memakai [`kiseri_cli::run`](/guide/cli/migrations#rust-migrations), yang menyematkannya.

## Cargo feature {#cargo-features}

`kiseri-cli` punya dua feature, keduanya aktif secara default:

| Feature | Menambahkan |
| --- | --- |
| `postgres` | Driver Postgres, dan URL `postgres://` serta `postgresql://` |
| `sqlite` | Driver SQLite, dan URL `sqlite:` |

Build tanpa salah satu feature tidak mengompilasi driver itu, dan URL untuknya gagal dengan menyebut feature-nya:

```text
error: this URL needs the SQLite driver, which this build leaves out; enable the `sqlite` feature of kiseri-cli
```

Untuk menyimpan satu driver di binary-mu sendiri, bergantung pada `kiseri-cli` dengan `default-features = false, features = ["sqlite"]`. Binary `kiseri` dari sebuah rilis membawa keduanya.
