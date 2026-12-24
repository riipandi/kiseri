---
title: Embedding dan feature
description: Masukkan perintah kiseri ke CLI-mu sendiri dengan crate kiseri-cli, dan bangun binary hanya dengan driver yang kamu butuhkan.
---

# Embedding dan feature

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

`GlobalArgs` menambahkan `-c`, `-D` (`--dir`), `--env-file`, dan `--database-url`. `Context::resolve` menemukan config, `.env`, dan URL persis seperti `kiseri`, dan `context.connect().await` membuka database untuk perintahmu sendiri, dan pada URL `mysql://` atau `mariadb://` ia membaca dari server apakah server itu MySQL atau MariaDB. `execute` menjalankan perintah dengan output dan [konfirmasi](/guide/cli/database#the-confirmation-on-destructive-commands) yang sama seperti `kiseri`. `Command` juga punya varian `Database`, `Sql`, `Init`, dan `Completions` kalau kamu menginginkannya.

`execute` membaca file `.sql` di folder migration dan seed, dan gagal pada file `.rs`. Proyek dengan migration Rust atau [seed Rust](/guide/cli/seeds#rust-seeds) memakai [`kiseri_cli::run`](/guide/cli/migrations#rust-migrations), yang menyematkannya.

## Cargo feature {#cargo-features}

`kiseri-cli` punya delapan feature. `mssql`, `mysql`, `postgres`, dan `sqlite` aktif secara default; `turso`, `libsql`, `duckdb`, dan `clickhouse` tidak:

| Feature | Menambahkan |
| --- | --- |
| `mssql` | Driver SQL Server, dengan TLS, dan URL `mssql://`. TLS-nya membangun library C, jadi build butuh compiler C |
| `mysql` | Driver MySQL dan MariaDB, dengan TLS, dan URL `mysql://` serta `mariadb://` |
| `postgres` | Driver Postgres, dengan TLS, dan URL `postgres://` serta `postgresql://` |
| `sqlite` | Driver SQLite, dan URL `sqlite:` |
| `turso` | Driver Turso, dan URL `turso:` |
| `libsql` | Driver libSQL, dan URL `http://` ke server libSQL |
| `duckdb` | Driver DuckDB, dengan DuckDB bawaan, dan URL `duckdb:`. Engine menambah menit pada build dan puluhan megabyte pada binary |
| `clickhouse` | Driver ClickHouse, dengan TLS, dan URL `clickhouse://` serta `clickhouses://` |

Build tanpa salah satu feature tidak mengompilasi driver itu, dan URL untuknya gagal dengan menyebut feature-nya:

```text
error: this URL needs the SQLite driver, which this build leaves out; enable the `sqlite` feature of kiseri-cli
```

Untuk menyimpan satu driver di binary-mu sendiri, bergantung pada `kiseri-cli` dengan `default-features = false, features = ["sqlite"]`. Binary `kiseri` dari sebuah rilis membawa enam di antaranya: `duckdb` dan `clickhouse` tidak disertakan.
