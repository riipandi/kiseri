//! Mirrors Kysely's `operation-node/where-node.ts`.

use super::ExpressionNode;

/// A `where` clause. Repeated `where` calls nest to the left: `and(and(a, b), c)`.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct WhereNode {
    /// The condition.
    pub where_: ExpressionNode,
}
