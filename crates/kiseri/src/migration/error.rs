//! What can go wrong with a migration before it runs, and while it runs.

use std::sync::Arc;

use thiserror::Error;

use super::{MigrationDirection, MigrationResult};
use crate::Error;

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
    /// A migration that ran failed. Its changes are rolled back when it ran in a transaction, and
    /// the migrations before it keep theirs.
    #[error("migration `{migration}` failed: {cause}")]
    Failed {
        /// The name of the migration that failed.
        migration: String,
        /// Whether it was going up or down.
        direction: MigrationDirection,
        /// What the database or the migration reported.
        #[source]
        cause: Box<Error>,
        /// The migrations of this run that finished before it, in order.
        completed: Vec<MigrationResult>,
    },
    /// An applied migration's file has changed since it ran. Restore it, or run with
    /// `ignore_checksum`.
    #[error("migration `{migration}` was applied with checksum {applied} but its file is now {current}")]
    ChecksumMismatch {
        /// The name of the migration.
        migration: String,
        /// The checksum recorded when it ran.
        applied: String,
        /// The checksum of the file now.
        current: String,
    },
    /// A pending migration has a lower version than one that already ran. Renumber it, or run
    /// with `allow_unordered`.
    #[error("migration `{migration}` is pending but `{latest}`, a later version, already ran")]
    OutOfOrder {
        /// The pending migration.
        migration: String,
        /// The applied migration with the highest version.
        latest: String,
    },
    /// An applied migration has no file.
    #[error("migration `{migration}` was applied but its file is missing")]
    Missing {
        /// The name recorded in the migration table.
        migration: String,
    },
    /// A rollback reaches a migration with no `down`, so nothing ran.
    #[error("migration `{migration}` has no down, so it cannot be rolled back")]
    Irreversible {
        /// The migration that cannot be undone.
        migration: String,
    },
    /// `migrate_to` named a migration that is neither applied nor pending.
    #[error("no migration named `{name}`")]
    NotFound {
        /// The name asked for.
        name: String,
    },
    /// Another migrator held the migration lock for the whole wait, so this run gave up before
    /// it touched the database. Postgres and libSQL wait for the lock; SQLite has one connection.
    ///
    /// Since v0.1.0.
    #[error("waited {waited:?} for the migration lock and gave up: another migrator holds it")]
    LockTimeout {
        /// How long the run waited.
        waited: std::time::Duration,
    },
    /// Another migrator took the migration lock after this run's lease lapsed, so this run
    /// stopped before the migration it was about to run. It is the `cause` of the
    /// [`Failed`](Self::Failed) that names that migration. The migrations the run finished stay
    /// recorded; the run that took the lock carries on from there.
    ///
    /// Since v0.2.0.
    #[error("another migrator took the migration lock after this run's lease lapsed, so this run stopped")]
    LockLost,
    /// The driver connects through a pooler that gives the database session to another client
    /// between transactions, so it cannot hold the migration lock. Nothing was sent to the
    /// database. Run migrations on a driver that connects to the database directly (on Neon, the
    /// connection string without `-pooler` in the host).
    ///
    /// Since v0.8.0.
    #[error(
        "cannot migrate through a transaction pooler, which does not keep the session that holds the migration lock: use a direct connection to the database"
    )]
    NoSession,
    /// A migration folder or file could not be read.
    #[error("cannot read `{path}`: {source}")]
    Io {
        /// The folder or file.
        path: String,
        /// The operating system's error.
        #[source]
        source: Arc<std::io::Error>,
    },
    /// The folder or a file in it is a symlink.
    ///
    /// Since v0.10.0.
    #[error("`{path}` is a symlink; migration folders and files must be real paths")]
    Symlink {
        /// The symlink path.
        path: String,
    },
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_lock_timeout_says_how_long_it_waited() {
        let error = MigrationError::LockTimeout {
            waited: Duration::from_secs(3600),
        };
        assert_eq!(
            error.to_string(),
            "waited 3600s for the migration lock and gave up: another migrator holds it"
        );
    }

    #[test]
    fn a_lost_lock_says_the_run_stopped() {
        assert_eq!(
            MigrationError::LockLost.to_string(),
            "another migrator took the migration lock after this run's lease lapsed, so this run stopped"
        );
    }
}
