//! Mirrors Kysely's `operation-node/partition-by-node.ts`.

use super::PartitionByItemNode;

/// A `partition by` clause.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct PartitionByNode {
    /// The partition keys, in order.
    pub items: Vec<PartitionByItemNode>,
}
