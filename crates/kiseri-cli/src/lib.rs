//! The `kiseri` command line as a library: the clap command types, the configuration [`Context`],
//! and [`execute`], so a program can embed kiseri's commands beside its own.
//!
//! Configuration comes from the nearest `kiseri.toml` and a `.env` beside it; the database URL from
//! `--database-url`, the config, or `DATABASE_URL`. The `postgres` and `sqlite` Cargo features
//! (both on by default) choose which drivers the build contains.
//!
//! Since v0.1.0.

mod cli;
mod config;
mod context;
mod dotenv;
mod error;
mod execute;
mod url;

use std::io::Write;
use std::process::ExitCode;

use clap::Parser;

pub use cli::{Cli, Command, DatabaseCommand, GlobalArgs, MigrationCommand, SeedCommand};
pub use config::Naming;
pub use context::Context;
pub use error::CliError;
pub use execute::execute;

/// The `kiseri` binary's entry point: parses the command line, runs the command, and reports a
/// failure on stderr as `error: <message>` followed by its causes. Exit codes: 0 on success, 1 when
/// the command fails, 2 for a usage error.
///
/// Since v0.1.0.
pub fn main() -> ExitCode {
    let cli = Cli::parse();
    match run_command(&cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            report(&error);
            ExitCode::from(error.exit_code())
        }
    }
}

fn run_command(cli: &Cli) -> Result<(), CliError> {
    // `init` and `completions` read no configuration, so a broken config above the directory cannot block them.
    let context = match cli.command {
        Command::Init | Command::Completions { .. } => Context::bare(&cli.global)?,
        _ => Context::resolve(&cli.global)?,
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| CliError::io("cannot start the async runtime", error))?;
    runtime.block_on(execute(&cli.command, &context))
}

fn report(error: &CliError) {
    let mut stderr = std::io::stderr().lock();
    let _ = writeln!(stderr, "error: {error}");
    let mut cause = std::error::Error::source(error);
    while let Some(next) = cause {
        let _ = writeln!(stderr, "  caused by: {next}");
        cause = next.source();
    }
}
