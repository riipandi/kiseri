//! Mirrors Kysely's `operation-node/alias-node.ts`.

use super::{ExpressionNode, IdentifierNode};

/// An expression with an `as` alias.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct AliasNode {
    /// The aliased expression.
    pub node: Box<ExpressionNode>,
    /// The alias.
    pub alias: IdentifierNode,
}
