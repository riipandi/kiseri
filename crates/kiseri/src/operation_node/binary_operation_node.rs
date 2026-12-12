//! Mirrors Kysely's `operation-node/binary-operation-node.ts`.

use super::{ExpressionNode, OperatorNode};

/// An operation with two operands, such as `a = b`.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct BinaryOperationNode {
    /// The left operand.
    pub left_operand: Box<ExpressionNode>,
    /// The operator.
    pub operator: OperatorNode,
    /// The right operand.
    pub right_operand: Box<ExpressionNode>,
}
