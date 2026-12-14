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
mod guard;
mod migration;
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
            name: "000009_azkaban".to_owned(),
        };
        let lines = error_lines(&CliError::Database(migration.into()));
        assert_eq!(lines, ["error: migration error: no migration named `000009_azkaban`"]);
    }

    #[test]
    fn an_io_error_lists_its_cause() {
        let io = std::io::Error::new(std::io::ErrorKind::NotFound, "no such file");
        let lines = error_lines(&CliError::io("cannot read migrations", io));
        assert_eq!(lines, ["error: cannot read migrations", "  caused by: no such file"]);
    }
}
