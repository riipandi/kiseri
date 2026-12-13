//! Mirrors Kysely's `operation-node/foreign-key-constraint-node.ts`.

use super::{ColumnNode, IdentifierNode, OnModifyForeignAction, ReferencesNode};

/// A `foreign key` table constraint.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct ForeignKeyConstraintNode {
    /// The referencing columns.
    pub columns: Vec<ColumnNode>,
    /// The referenced table and columns.
    pub references: ReferencesNode,
    /// The `on delete` action.
    pub on_delete: Option<OnModifyForeignAction>,
    /// The `on update` action.
    pub on_update: Option<OnModifyForeignAction>,
    /// The constraint name.
    pub name: Option<IdentifierNode>,
    /// `deferrable` or `not deferrable`; nothing when `None`.
    pub deferrable: Option<bool>,
    /// `initially deferred` or `initially immediate`; nothing when `None`.
    pub initially_deferred: Option<bool>,
}
