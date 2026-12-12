//! Mirrors Kysely's `operation-node/group-by-item-node.ts`.

use super::ExpressionNode;

/// One grouping key.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupByItemNode {
    /// The grouped expression.
    pub group_by: ExpressionNode,
}
