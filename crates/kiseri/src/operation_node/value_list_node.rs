//! Mirrors Kysely's `operation-node/value-list-node.ts`.

use super::ExpressionNode;

/// A parenthesized list of expressions.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct ValueListNode {
    /// The list items.
    pub values: Vec<ExpressionNode>,
}
