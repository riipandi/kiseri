//! Mirrors Kysely's `operation-node/merge-query-node.ts`, `when-node.ts`, and `matched-node.ts`.

use super::{ColumnNode, ColumnUpdateNode, ExpressionNode, JoinNode, ReturningNode, WithNode};

/// A `merge` query.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct MergeQueryNode {
    /// The `with` clause.
    pub with: Option<WithNode>,
    /// The target table, possibly aliased.
    pub into: ExpressionNode,
    /// The `using` clause: the source table and the `on` condition that matches it to the target.
    pub using: JoinNode,
    /// The `when` branches, in order.
    pub whens: Vec<MergeWhenNode>,
    /// The `returning` clause.
    pub returning: Option<ReturningNode>,
}

/// One `when [not] matched [by source] [and condition] then action` branch of a
/// [`MergeQueryNode`].
///
/// Kysely holds the `matched` part and the condition in one `and` chain of a `WhenNode`; here
/// they are fields, so the printed SQL is the same.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct MergeWhenNode {
    /// Which rows the branch handles.
    pub matched: MergeMatch,
    /// The extra condition after `and`.
    pub condition: Option<ExpressionNode>,
    /// What happens to those rows.
    pub action: MergeAction,
}

/// Which rows a [`MergeWhenNode`] handles.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MergeMatch {
    /// `matched`: a source row that has a target row.
    Matched,
    /// `not matched`: a source row with no target row.
    NotMatched,
    /// `not matched by source`: a target row with no source row.
    NotMatchedBySource,
}

/// The action after `then` in a [`MergeWhenNode`].
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub enum MergeAction {
    /// `delete`.
    Delete,
    /// `do nothing`.
    DoNothing,
    /// `update set ..`.
    Update(Vec<ColumnUpdateNode>),
    /// `insert (columns) values (values)`.
    Insert {
        /// The inserted columns.
        columns: Vec<ColumnNode>,
        /// One value per column.
        values: Vec<ExpressionNode>,
    },
}
