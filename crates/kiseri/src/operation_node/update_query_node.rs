//! Mirrors Kysely's `operation-node/update-query-node.ts`.

use super::{
    ColumnUpdateNode, ExplainNode, ExpressionNode, FromNode, JoinNode, LimitNode, OrderByNode, ReturningNode,
    WhereNode, WithNode,
};

/// An `update` query.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct UpdateQueryNode {
    /// The `with` clause.
    pub with: Option<WithNode>,
    /// The tables updated, possibly aliased: one, or several in MySQL's `update a, b set ..`.
    ///
    /// Since v0.5.0.
    pub tables: Vec<ExpressionNode>,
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
    /// The `order by` clause, which follows `returning`.
    ///
    /// Since v0.3.0.
    pub order_by: Option<OrderByNode>,
    /// The `limit` clause.
    ///
    /// Since v0.3.0.
    pub limit: Option<LimitNode>,
    /// The SQL `modify_end` adds after the query, in the order written.
    ///
    /// Since v0.5.0.
    pub end_modifiers: Vec<ExpressionNode>,
    /// The `explain` before the query.
    ///
    /// Since v0.5.0.
    pub explain: Option<ExplainNode>,
}
