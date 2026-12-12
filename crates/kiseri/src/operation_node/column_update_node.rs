//! Mirrors Kysely's `operation-node/column-update-node.ts`.

use super::ExpressionNode;

/// One `column = value` assignment of an `update`.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct ColumnUpdateNode {
    /// The assigned column.
    pub column: ExpressionNode,
    /// The new value.
    pub value: ExpressionNode,
}
