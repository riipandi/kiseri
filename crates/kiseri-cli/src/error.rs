use std::error::Error;
use std::fmt;
use std::io;
use std::path::PathBuf;

/// What a command can fail with. No variant ever holds a secret: a URL appears with its password
/// masked, and a `.env` value never appears.
///
/// Since v0.1.0.
#[derive(Debug)]
#[non_exhaustive]
pub enum CliError {
    /// A problem with `kiseri.toml`, `.env`, the database URL, or a driver compiled out of this build.
    ///
    /// Since v0.1.0.
    Config(String),
    /// A file `init` would have overwritten.
    ///
    /// Since v0.1.0.
    Exists(PathBuf),
    /// A file or directory operation failed.
    ///
    /// Since v0.1.0.
    Io {
        /// What the command was doing.
        context: String,
        /// The operating system's error.
        source: io::Error,
    },
    /// The database or a migration failed.
    ///
    /// Since v0.1.0.
    Database(kiseri::Error),
    /// An argument a command cannot use, such as a migration name that is not snake case.
    ///
    /// Since v0.1.0.
    Invalid(String),
    /// A destructive command the guard stopped: a database that is not local, with no `--force`
    /// and no confirmation.
    ///
    /// Since v0.1.0.
    Refused(String),
    /// The runner of Rust migrations is missing, will not start, or ended without an exit code.
    ///
    /// Since v0.1.0.
    Runner(String),
    /// A command whose implementation has not shipped yet.
    ///
    /// Since v0.1.0.
    NotImplemented(&'static str),
}

impl CliError {
    pub(crate) fn config(message: impl Into<String>) -> Self {
        Self::Config(message.into())
    }

    pub(crate) fn io(context: impl Into<String>, source: io::Error) -> Self {
        Self::Io {
            context: context.into(),
            source,
        }
    }

    /// The process exit code of a failed command: 1. A usage error never reaches here; clap exits
    /// with 2 itself.
    ///
    /// Since v0.1.0.
    pub fn exit_code(&self) -> u8 {
        1
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config(message) | Self::Invalid(message) | Self::Refused(message) | Self::Runner(message) => {
                f.write_str(message)
            }
            Self::Exists(path) => write!(f, "{} already exists; refusing to overwrite it", path.display()),
            Self::Io { context, .. } => f.write_str(context),
            Self::Database(error) => fmt::Display::fmt(error, f),
            Self::NotImplemented(command) => write!(f, "`{command}` is not implemented yet"),
        }
    }
}

impl Error for CliError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Database(error) => error.source(),
            _ => None,
        }
    }
}

impl From<kiseri::Error> for CliError {
    fn from(error: kiseri::Error) -> Self {
        Self::Database(error)
    }
}
