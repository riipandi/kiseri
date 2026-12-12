//! Mirrors Kysely's `operation-node/parens-node.ts`.

use super::ExpressionNode;

/// An expression in parentheses.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct ParensNode {
    /// The wrapped expression.
    pub node: Box<ExpressionNode>,
}
