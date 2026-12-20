//! Mirrors Kysely's `operation-node/alter-table-node.ts`.

use super::{
    AddColumnNode, AddConstraintNode, AddIndexNode, AlterColumnNode, DropColumnNode, DropConstraintNode,
    IdentifierNode, ModifyColumnNode, RenameColumnNode, RenameConstraintNode, TableNode,
};

/// One column alteration of an `alter table` statement.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub enum AlterTableColumnAlterationNode {
    /// `add column`.
    AddColumn(Box<AddColumnNode>),
    /// `drop column`.
    DropColumn(DropColumnNode),
    /// `rename column`.
    RenameColumn(RenameColumnNode),
    /// `alter column`.
    AlterColumn(AlterColumnNode),
    /// `modify column`.
    ///
    /// Since v0.3.0.
    ModifyColumn(Box<ModifyColumnNode>),
}

/// An `alter table` statement.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct AlterTableNode {
    /// The table.
    pub table: TableNode,
    /// The new table name.
    pub rename_to: Option<TableNode>,
    /// The new schema.
    pub set_schema: Option<IdentifierNode>,
    /// The column alterations, in order.
    pub column_alterations: Vec<AlterTableColumnAlterationNode>,
    /// The constraint to add.
    pub add_constraint: Option<AddConstraintNode>,
    /// The constraint to drop.
    pub drop_constraint: Option<DropConstraintNode>,
    /// The constraint to rename.
    pub rename_constraint: Option<RenameConstraintNode>,
    /// The index to add.
    ///
    /// Since v0.3.0.
    pub add_index: Option<AddIndexNode>,
}
