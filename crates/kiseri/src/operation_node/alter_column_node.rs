//! Mirrors Kysely's `operation-node/alter-column-node.ts`.

use super::{ColumnNode, ExpressionNode};

/// An `alter column` alteration; one field is set.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct AlterColumnNode {
    /// The column.
    pub column: ColumnNode,
    /// The new data type.
    pub data_type: Option<ExpressionNode>,
    /// The new default.
    pub set_default: Option<ExpressionNode>,
    /// `drop default`.
    pub drop_default: bool,
    /// `set not null`.
    pub set_not_null: bool,
    /// `drop not null`.
    pub drop_not_null: bool,
}
