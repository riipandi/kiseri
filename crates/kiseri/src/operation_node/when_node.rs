//! Mirrors Kysely's `operation-node/when-node.ts`.

use super::ExpressionNode;

/// One `when condition then result` branch of a [`CaseNode`](super::CaseNode).
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct WhenNode {
    /// The condition, or the compared value in the `case value when ..` form.
    pub condition: Box<ExpressionNode>,
    /// The result after `then`.
    pub result: Option<Box<ExpressionNode>>,
}
