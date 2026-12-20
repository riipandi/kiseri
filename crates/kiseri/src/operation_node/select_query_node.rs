//! Mirrors Kysely's `operation-node/select-query-node.ts`.

use super::{
    ExplainNode, ExpressionNode, FromNode, GroupByNode, HavingNode, JoinNode, LimitNode, OffsetNode, OrderByNode,
    SelectModifierNode, SelectionNode, SetOperationNode, WhereNode, WithNode,
};

/// A `select` query.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectQueryNode {
    /// The `with` clause.
    pub with: Option<WithNode>,
    /// The `from` clause.
    pub from: Option<FromNode>,
    /// The expressions of `distinct on (..)`; empty when the query has none.
    pub distinct_on: Vec<ExpressionNode>,
    /// The keywords between `select` and the selection, in the order written.
    pub front_modifiers: Vec<SelectModifierNode>,
    /// The selected columns; empty until the builder adds one.
    pub selections: Vec<SelectionNode>,
    /// The joins, in the order written.
    pub joins: Vec<JoinNode>,
    /// The `group by` clause.
    pub group_by: Option<GroupByNode>,
    /// The set operations that follow `having`, in the order written; the `order by`, `limit`, and
    /// `offset` clauses apply to the combined result.
    pub set_operations: Vec<SetOperationNode>,
    /// The `order by` clause.
    pub order_by: Option<OrderByNode>,
    /// The `where` clause.
    pub where_: Option<WhereNode>,
    /// The `limit` clause.
    pub limit: Option<LimitNode>,
    /// The `offset` clause.
    pub offset: Option<OffsetNode>,
    /// The `having` clause.
    pub having: Option<HavingNode>,
    /// The keywords after `offset`, such as `for update` and `skip locked`, in the order written.
    pub end_modifiers: Vec<SelectModifierNode>,
    /// The SQL `modify_end` adds after the keywords of `end_modifiers`, in the order written.
    ///
    /// Since v0.5.0.
    pub raw_end_modifiers: Vec<ExpressionNode>,
    /// The `explain` before the query.
    ///
    /// Since v0.5.0.
    pub explain: Option<ExplainNode>,
}
