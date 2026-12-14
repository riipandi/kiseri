//! The `kiseri` binary: a thin shell over [`kiseri_cli::main`].

use std::process::ExitCode;

fn main() -> ExitCode {
    kiseri_cli::main()
}
