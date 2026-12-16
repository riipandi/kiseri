//! Mirrors Kysely's `operation-node/set-operation-node.ts`.

use super::ExpressionNode;

/// A set operation that combines a query with another: `union`, `intersect`, or `except`.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct SetOperationNode {
    /// The operator.
    pub operator: SetOperator,
    /// The query on the right of the operator.
    pub expression: ExpressionNode,
    /// Whether the operator keeps duplicates (`all`).
    pub all: bool,
}

/// The operator of a [`SetOperationNode`].
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetOperator {
    /// `union`.
    Union,
    /// `intersect`.
    Intersect,
    /// `except`.
    Except,
}
