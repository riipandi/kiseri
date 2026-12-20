//! Mirrors Kysely's `operation-node/on-duplicate-key-node.ts`.

use super::ColumnUpdateNode;

/// The `on duplicate key update` clause of an insert (MySQL and MariaDB).
///
/// Since v0.3.0.
#[derive(Clone, Debug, PartialEq)]
pub struct OnDuplicateKeyNode {
    /// The assignments applied to the row that already exists.
    pub updates: Vec<ColumnUpdateNode>,
}
