//! Mirrors Kysely's `operation-node/insert-query-node.ts`.

use super::{
    ColumnNode, ExpressionNode, OnConflictNode, OnDuplicateKeyNode, OrActionNode, ReturningNode, TableNode, ValuesNode,
    WithNode,
};

/// An `insert` query.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct InsertQueryNode {
    /// The `with` clause.
    pub with: Option<WithNode>,
    /// The table inserted into.
    pub into: Option<TableNode>,
    /// The named columns; empty when the insert names none.
    pub columns: Vec<ColumnNode>,
    /// The rows to insert.
    pub values: Option<ValuesNode>,
    /// The query whose rows are inserted, in place of `values`.
    pub expression: Option<ExpressionNode>,
    /// The `on conflict` clause.
    pub on_conflict: Option<OnConflictNode>,
    /// The `on duplicate key update` clause.
    ///
    /// Since v0.3.0.
    pub on_duplicate_key: Option<OnDuplicateKeyNode>,
    /// The `or <action>` of `insert or <action>`.
    pub or_action: Option<OrActionNode>,
    /// Whether the statement is `insert ignore into`.
    ///
    /// Since v0.3.0.
    pub ignore: bool,
    /// Whether the statement is `replace into` in place of `insert into`.
    pub replace: bool,
    /// The `returning` clause.
    pub returning: Option<ReturningNode>,
    /// Whether the query is `insert ... default values`.
    pub default_values: bool,
}
