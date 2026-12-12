//! Mirrors Kysely's `operation-node/unary-operation-node.ts`.

use super::{ExpressionNode, OperatorNode};

/// An operation with one operand, such as `not a`.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct UnaryOperationNode {
    /// The operator.
    pub operator: OperatorNode,
    /// The operand.
    pub operand: Box<ExpressionNode>,
}
