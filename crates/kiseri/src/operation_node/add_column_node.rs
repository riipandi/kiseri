//! Mirrors Kysely's `operation-node/add-column-node.ts`.

use super::ColumnDefinitionNode;

/// An `add column` alteration.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct AddColumnNode {
    /// The new column.
    pub column: ColumnDefinitionNode,
}
