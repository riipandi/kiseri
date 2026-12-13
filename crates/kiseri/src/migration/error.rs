//! What can go wrong with a migration before it runs, and while it runs.

use std::sync::Arc;

use thiserror::Error;

/// Why a migration could not be read, validated, or run. [`Error::Migration`](crate::Error::Migration)
/// carries it.
///
/// Since v0.1.0.
#[derive(Clone, Debug, Error)]
#[non_exhaustive]
pub enum MigrationError {
    /// A migration file name is not `<version>_<name>.sql` or `.rs`, or a Rust file sits where
    /// only SQL files are read.
    #[error("invalid migration file name `{file}`: {message}")]
    InvalidName {
        /// The file name as given.
        file: String,
        /// What is wrong with it.
        message: String,
    },
    /// Two migrations have the same version, so their order is undefined.
    #[error("migrations `{first}` and `{second}` have the same version {version}")]
    DuplicateVersion {
        /// The shared version.
        version: u64,
        /// The first file, in name order.
        first: String,
        /// The second file.
        second: String,
    },
    /// A SQL migration file does not follow the marker format.
    #[error("{file}:{line}: {message}")]
    Parse {
        /// The file name.
        file: String,
        /// The 1-based line the problem is on.
        line: usize,
        /// What is wrong.
        message: String,
    },
    /// A migration folder or file could not be read.
    #[error("cannot read `{path}`: {source}")]
    Io {
        /// The folder or file.
        path: String,
        /// The operating system's error.
        #[source]
        source: Arc<std::io::Error>,
    },
}
