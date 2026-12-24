//! The `kiseri` command line as a library: the clap command types, the configuration [`Context`],
//! and [`execute`], so a program can embed Kiseri's commands beside its own.
//!
//! Configuration comes from the nearest `kiseri.toml` and a `.env` beside it; the database URL from
//! `--database-url`, the config, or `DATABASE_URL`. The `mssql`, `mysql`, `postgres`, and `sqlite` Cargo
//! features choose which drivers the build contains, and are on by default; `clickhouse`, `duckdb`,
//! `libsql`, and `turso` are off.
//!
//! Since v0.1.0.

mod cli;
mod config;
mod context;
mod database;
mod dotenv;
mod error;
mod execute;
mod guard;
mod migration;
#[cfg(any(feature = "mysql", feature = "postgres"))]
mod root_cert;
mod runner;
mod schema;
mod seed;
mod session;
mod sql;
#[cfg(feature = "postgres")]
mod tls;
mod url;

use std::ffi::OsString;
use std::io::Write;
use std::process::ExitCode;

use clap::Parser;
use kiseri::migration::{Migration, Seed};

pub use cli::{Cli, Command, DatabaseCommand, GlobalArgs, MigrationCommand, SchemaCommand, SeedCommand};
pub use config::Naming;
pub use context::Context;
pub use error::CliError;
pub use execute::execute;

use migration::Source;

/// The `kiseri` binary's entry point: parses the command line, runs the command, and reports a
/// failure on stderr as `error: <message>` followed by its causes. Exit codes: 0 on success, 1 when
/// the command fails, 2 for a usage error.
///
/// A command that works on the database through the migrations, in a folder that holds a Rust
/// migration (`.rs`), goes to the `[migrations] runner` instead, and so do `seed:run` and the
/// `--seed` flags of `migration:run` and `migration:fresh` when the seeds folder holds a Rust seed:
/// the program starts in the config directory with this command line, and its exit code becomes
/// this process's. Without a runner the command fails and names the key.
///
/// Since v0.1.0.
pub fn main() -> ExitCode {
    let cli = Cli::parse();
    finish(start(&cli, &Source::Folder, true))
}

/// The entry point of a binary that carries the user's Rust migrations and seeds: the same command
/// line and output as `kiseri`, with `migrations` (usually `kiseri::migrations!("migrations")`) and
/// `seeds` (usually `kiseri::seeds!("seeds")`) in place of the two folders, and it never hands the
/// command to a runner. Point `[migrations] runner` at this binary so `kiseri migration:run`,
/// `kiseri seed:run`, and their siblings reach it. A binary without seeds passes `Vec::new()`.
///
/// It returns the exit code to return from `main`: 0 on success, 1 when the command fails, 2 for
/// a usage error.
///
/// `kiseri::migrations!("migrations")` and `kiseri::seeds!("seeds")` build the lists from the
/// folders; `Migration::rust` and `Seed::rust` build one entry from a function:
///
/// ```no_run
/// use std::process::ExitCode;
///
/// use kiseri::driver::BoxFuture;
/// use kiseri::migration::{Migration, Seed};
/// use kiseri::{QueryCreator, Result, Value};
///
/// fn up(db: &QueryCreator) -> BoxFuture<'_, Result<()>> {
///     Box::pin(async move { db.schema().create_table("wizard").add_column("id", "integer").execute().await })
/// }
///
/// fn sort_wizards(db: &QueryCreator) -> BoxFuture<'_, Result<()>> {
///     Box::pin(async move {
///         db.insert_into("wizard").values([("id", Value::from(1))]).execute_result().await.map(drop)
///     })
/// }
///
/// fn main() -> ExitCode {
///     kiseri_cli::run(
///         vec![Migration::rust("00000001_create_wizard_table.rs", "fn up() {}", up)],
///         vec![Seed::rust("sort_wizards.rs", sort_wizards)],
///     )
/// }
/// ```
///
/// Since v0.1.0.
pub fn run(migrations: Vec<Migration>, seeds: Vec<Seed>) -> ExitCode {
    let cli = Cli::parse();
    finish(start(&cli, &Source::Embedded { migrations, seeds }, false))
}

fn finish(result: Result<u8, CliError>) -> ExitCode {
    match result {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            report(&error);
            ExitCode::from(error.exit_code())
        }
    }
}

/// Resolves the context and runs the command, or hands it to the runner when `delegate` is set
/// and the folder holds Rust migrations. Returns the exit code.
fn start(cli: &Cli, source: &Source, delegate: bool) -> Result<u8, CliError> {
    // `init` and `completions` read no configuration, so a broken config above the directory cannot block them.
    let context = match cli.command {
        Command::Init | Command::Completions { .. } => Context::bare(&cli.global)?,
        _ => Context::resolve(&cli.global)?,
    };
    if delegate && let Some(why) = runner::needed(&cli.command, context.migrations_dir(), context.seeds_dir()) {
        let args: Vec<OsString> = std::env::args_os().skip(1).collect();
        return runner::delegate(&context, &args, &why);
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| CliError::io("cannot start the async runtime", error))?;
    runtime
        .block_on(execute::execute_with(&cli.command, &context, source))
        .map(|()| 0)
}

fn report(error: &CliError) {
    let mut stderr = std::io::stderr().lock();
    for line in error_lines(error) {
        let _ = writeln!(stderr, "{line}");
    }
}

/// `error: <message>`, then one `caused by:` line per cause. A wrapper that already prints its
/// cause's text (`migration error: <cause>`) does not get the cause repeated.
fn error_lines(error: &CliError) -> Vec<String> {
    let mut lines = vec![format!("error: {error}")];
    let mut shown = error.to_string();
    let mut cause = std::error::Error::source(error);
    while let Some(next) = cause {
        let text = next.to_string();
        if !shown.contains(&text) {
            lines.push(format!("  caused by: {text}"));
            shown = text;
        }
        cause = next.source();
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cause_the_message_already_holds_is_not_repeated() {
        let migration = kiseri::migration::MigrationError::NotFound {
            name: "00000009_azkaban".to_owned(),
        };
        let lines = error_lines(&CliError::Database(migration.into()));
        assert_eq!(lines, ["error: migration error: no migration named `00000009_azkaban`"]);
    }

    #[test]
    fn an_io_error_lists_its_cause() {
        let io = std::io::Error::new(std::io::ErrorKind::NotFound, "no such file");
        let lines = error_lines(&CliError::io("cannot read migrations", io));
        assert_eq!(lines, ["error: cannot read migrations", "  caused by: no such file"]);
    }
}
