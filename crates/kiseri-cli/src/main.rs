//! The `kiseri` command-line tool: migrations, seeds, and one-off queries.

use std::process::ExitCode;

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        Some("-V" | "--version") => {
            println!("kiseri {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("kiseri: unknown argument `{other}`; no commands exist yet");
            ExitCode::FAILURE
        }
        None => {
            println!("kiseri {}: no commands exist yet", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
    }
}
