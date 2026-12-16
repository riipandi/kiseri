//! Mirrors Kysely's `operation-node/insert-query-node.ts`.

use super::{ColumnNode, ExpressionNode, ReturningNode, TableNode, ValuesNode, WithNode};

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
    /// The `returning` clause.
    pub returning: Option<ReturningNode>,
    /// Whether the query is `insert ... default values`.
    pub default_values: bool,
}
