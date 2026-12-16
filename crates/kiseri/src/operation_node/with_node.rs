//! Mirrors Kysely's `operation-node/with-node.ts`.

use super::CommonTableExpressionNode;

/// The `with` clause that opens a query.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct WithNode {
    /// The common table expressions, in the order written.
    pub expressions: Vec<CommonTableExpressionNode>,
    /// Whether the clause is `with recursive`.
    pub recursive: bool,
}
