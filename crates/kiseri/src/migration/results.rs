//! What a [`Migrator`](super::Migrator) reports: results, the info hooks receive, and the status.

use std::time::Duration;

/// Which way a migration ran.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MigrationDirection {
    /// Applied: its `up` ran.
    Up,
    /// Rolled back: its `down` ran.
    Down,
}

/// A migration that is about to run, as the `on_migrating` and `on_failed` hooks see it.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct MigrationInfo {
    /// The migration's name.
    pub name: String,
    /// The migration's version.
    pub version: u64,
    /// Whether it goes up or down.
    pub direction: MigrationDirection,
    /// The batch it is recorded in (going up) or was recorded in (going down).
    pub batch: u32,
}

/// A migration that ran.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct MigrationResult {
    /// The migration's name.
    pub name: String,
    /// Whether it went up or down.
    pub direction: MigrationDirection,
    /// The batch it was recorded in (going up) or removed from (going down).
    pub batch: u32,
    /// How long its `up` or `down` took, without the bookkeeping.
    pub duration: Duration,
}

/// Where a migration stands.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MigrationState {
    /// It ran, and its file is unchanged.
    Applied,
    /// It has not run.
    Pending,
    /// It ran, but its file has changed since.
    Changed,
    /// It ran, but its file is gone.
    Missing,
}

/// One migration's line of `Migrator::status`.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct MigrationStatus {
    /// The migration's name.
    pub name: String,
    /// The migration's version.
    pub version: u64,
    /// Where it stands.
    pub state: MigrationState,
    /// The batch it ran in; `None` while pending.
    pub batch: Option<u32>,
    /// When it ran, as the database prints its `current_timestamp` (Postgres uses the session's
    /// time zone); `None` while pending.
    pub executed_at: Option<String>,
}
