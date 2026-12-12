//! Mirrors Kysely's `operation-node/insert-query-node.ts`.

use super::{ColumnNode, ReturningNode, TableNode, ValuesNode};

/// An `insert` query.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct InsertQueryNode {
    /// The table inserted into.
    pub into: Option<TableNode>,
    /// The named columns; empty when the insert names none.
    pub columns: Vec<ColumnNode>,
    /// The rows to insert.
    pub values: Option<ValuesNode>,
    /// The `returning` clause.
    pub returning: Option<ReturningNode>,
    /// Whether the query is `insert ... default values`.
    pub default_values: bool,
}
