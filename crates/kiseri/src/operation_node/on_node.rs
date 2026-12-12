//! Mirrors Kysely's `operation-node/on-node.ts`.

use super::ExpressionNode;

/// A join `on` condition. Repeated calls nest to the left, as in `WhereNode`.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct OnNode {
    /// The condition.
    pub on: ExpressionNode,
}
