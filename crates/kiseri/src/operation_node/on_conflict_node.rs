//! Mirrors Kysely's `operation-node/on-conflict-node.ts`.

use super::{ColumnNode, ColumnUpdateNode, ExpressionNode, IdentifierNode, WhereNode};

/// The `on conflict` clause of an insert.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct OnConflictNode {
    /// The conflict target as a column list.
    pub columns: Vec<ColumnNode>,
    /// The conflict target as a constraint name (`on conflict on constraint "name"`).
    pub constraint: Option<IdentifierNode>,
    /// The conflict target as an index expression.
    pub index_expression: Option<ExpressionNode>,
    /// The condition on the target index (a partial index).
    pub index_where: Option<WhereNode>,
    /// The assignments of `do update set`; `None` when the clause does not update.
    pub updates: Option<Vec<ColumnUpdateNode>>,
    /// The condition that must hold for the update to run.
    pub update_where: Option<WhereNode>,
    /// Whether the clause is `do nothing`.
    pub do_nothing: bool,
}
