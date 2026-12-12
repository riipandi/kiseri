//! Mirrors Kysely's `operation-node/having-node.ts`.

use super::ExpressionNode;

/// A `having` clause. Repeated calls nest to the left, as in `WhereNode`.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct HavingNode {
    /// The condition.
    pub having: ExpressionNode,
}
