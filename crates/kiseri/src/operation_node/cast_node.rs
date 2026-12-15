//! Mirrors Kysely's `operation-node/cast-node.ts`.

use super::ExpressionNode;

/// `cast(expression as data_type)`.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct CastNode {
    /// The expression that is converted.
    pub node: Box<ExpressionNode>,
    /// The target type: a [`DataTypeNode`](super::DataTypeNode), or an expression for a type
    /// outside the list.
    pub data_type: Box<ExpressionNode>,
}
