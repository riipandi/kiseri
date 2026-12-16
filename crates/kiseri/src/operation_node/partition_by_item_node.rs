//! Mirrors Kysely's `operation-node/partition-by-item-node.ts`.

use super::ExpressionNode;

/// One partition key.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct PartitionByItemNode {
    /// The partitioned expression.
    pub partition_by: ExpressionNode,
}
