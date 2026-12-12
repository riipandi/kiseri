//! Mirrors Kysely's `operation-node/and-node.ts`.

use super::ExpressionNode;

/// Two conditions joined by `and`.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct AndNode {
    /// The left condition.
    pub left: Box<ExpressionNode>,
    /// The right condition.
    pub right: Box<ExpressionNode>,
}
