//! Mirrors Kysely's `operation-node/rename-column-node.ts`.

use super::ColumnNode;

/// A `rename column` alteration.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct RenameColumnNode {
    /// The old name.
    pub column: ColumnNode,
    /// The new name.
    pub rename_to: ColumnNode,
}
