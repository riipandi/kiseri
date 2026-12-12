//! Mirrors Kysely's `operation-node/from-node.ts`.

use super::ExpressionNode;

/// A `from` clause.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct FromNode {
    /// The tables or subqueries, possibly aliased.
    pub froms: Vec<ExpressionNode>,
}
