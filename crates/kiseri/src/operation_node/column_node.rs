//! Mirrors Kysely's `operation-node/column-node.ts`.

use super::IdentifierNode;

/// A column name.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct ColumnNode {
    /// The name.
    pub column: IdentifierNode,
}
