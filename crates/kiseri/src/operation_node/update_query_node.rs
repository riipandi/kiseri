//! Mirrors Kysely's `operation-node/update-query-node.ts`.

use super::{ColumnUpdateNode, ExpressionNode, FromNode, JoinNode, ReturningNode, WhereNode, WithNode};

/// An `update` query.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct UpdateQueryNode {
    /// The `with` clause.
    pub with: Option<WithNode>,
    /// The table updated, possibly aliased.
    pub table: Option<ExpressionNode>,
    /// The `from` clause, after `set`.
    pub from: Option<FromNode>,
    /// The joins that follow `from`; empty unless `from` is set.
    pub joins: Vec<JoinNode>,
    /// The `where` clause.
    pub where_: Option<WhereNode>,
    /// The `set` assignments; empty until the builder adds one.
    pub updates: Vec<ColumnUpdateNode>,
    /// The `returning` clause.
    pub returning: Option<ReturningNode>,
}
