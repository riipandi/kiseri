//! Mirrors Kysely's `operation-node/order-by-node.ts`.

use super::OrderByItemNode;

/// An `order by` clause.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderByNode {
    /// The sort keys, in order.
    pub items: Vec<OrderByItemNode>,
}
