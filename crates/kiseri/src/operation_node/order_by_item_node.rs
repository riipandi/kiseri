//! Mirrors Kysely's `operation-node/order-by-item-node.ts`.

use super::{ExpressionNode, RawNode};

/// One sort key.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderByItemNode {
    /// The sorted expression.
    pub order_by: ExpressionNode,
    /// The `asc` or `desc` text; the database default when absent.
    pub direction: Option<RawNode>,
}
