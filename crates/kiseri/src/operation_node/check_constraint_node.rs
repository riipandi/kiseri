//! Mirrors Kysely's `operation-node/check-constraint-node.ts`.

use super::{ExpressionNode, IdentifierNode};

/// A `check` constraint, named in a table or alteration and unnamed on a column.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct CheckConstraintNode {
    /// The condition.
    pub expression: ExpressionNode,
    /// The constraint name.
    pub name: Option<IdentifierNode>,
}
