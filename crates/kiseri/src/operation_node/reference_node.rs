//! Mirrors Kysely's `operation-node/reference-node.ts`.

use super::{ColumnNode, SelectAllNode, TableNode};

/// A column reference, optionally qualified by a table.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct ReferenceNode {
    /// The column, or `*`.
    pub column: ReferenceColumn,
    /// The qualifying table.
    pub table: Option<TableNode>,
}

/// The column part of a reference: a named column or `*`.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub enum ReferenceColumn {
    /// A column.
    Column(ColumnNode),
    /// `*`.
    SelectAll(SelectAllNode),
}
