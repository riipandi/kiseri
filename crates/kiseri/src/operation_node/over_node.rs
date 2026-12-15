//! Mirrors Kysely's `operation-node/over-node.ts`.

use super::{OrderByNode, PartitionByNode};

/// The window of an aggregate function: `over(partition by .. order by ..)`.
///
/// Since v0.1.0.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OverNode {
    /// The `partition by` clause.
    pub partition_by: Option<PartitionByNode>,
    /// The `order by` clause.
    pub order_by: Option<OrderByNode>,
}
