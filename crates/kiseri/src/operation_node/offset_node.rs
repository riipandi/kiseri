//! Mirrors Kysely's `operation-node/offset-node.ts`.

use super::ExpressionNode;

/// An `offset` clause.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct OffsetNode {
    /// The skipped row count, normally a bound value.
    pub offset: ExpressionNode,
}
