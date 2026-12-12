//! Mirrors Kysely's `operation-node/group-by-node.ts`.

use super::GroupByItemNode;

/// A `group by` clause.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupByNode {
    /// The grouping keys, in order.
    pub items: Vec<GroupByItemNode>,
}
