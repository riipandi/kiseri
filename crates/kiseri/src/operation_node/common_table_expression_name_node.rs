//! Mirrors Kysely's `operation-node/common-table-expression-name-node.ts`.

use super::{ColumnNode, TableNode};

/// The name of a common table expression, with the optional list of its columns.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct CommonTableExpressionNameNode {
    /// The name.
    pub table: TableNode,
    /// The column list; empty when the name has none.
    pub columns: Vec<ColumnNode>,
}
