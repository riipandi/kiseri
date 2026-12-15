//! Mirrors Kysely's `operation-node/using-node.ts`.

use super::ExpressionNode;

/// The `using` clause of a `delete`.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct UsingNode {
    /// The tables or subqueries, possibly aliased.
    pub tables: Vec<ExpressionNode>,
}
