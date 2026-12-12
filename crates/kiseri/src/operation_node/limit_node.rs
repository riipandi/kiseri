//! Mirrors Kysely's `operation-node/limit-node.ts`.

use super::ExpressionNode;

/// A `limit` clause.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct LimitNode {
    /// The row count, normally a bound value.
    pub limit: ExpressionNode,
}
