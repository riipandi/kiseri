//! Mirrors Kysely's `operation-node/common-table-expression-node.ts`.

use super::{CommonTableExpressionNameNode, ExpressionNode};

/// One common table expression of a `with` clause: `name as (query)`.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct CommonTableExpressionNode {
    /// The name, with its column list.
    pub name: CommonTableExpressionNameNode,
    /// `Some(true)` writes `materialized`, `Some(false)` writes `not materialized`.
    pub materialized: Option<bool>,
    /// The query.
    pub expression: ExpressionNode,
}
