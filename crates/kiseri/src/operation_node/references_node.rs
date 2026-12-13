//! Mirrors Kysely's `operation-node/references-node.ts`.

use super::{ColumnNode, TableNode};

/// What a foreign key does to the referencing row when the referenced row is deleted or updated.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnModifyForeignAction {
    /// `cascade`.
    Cascade,
    /// `no action`.
    NoAction,
    /// `restrict`.
    Restrict,
    /// `set default`.
    SetDefault,
    /// `set null`.
    SetNull,
}

impl OnModifyForeignAction {
    /// The SQL spelling.
    ///
    /// Since v0.1.0.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cascade => "cascade",
            Self::NoAction => "no action",
            Self::Restrict => "restrict",
            Self::SetDefault => "set default",
            Self::SetNull => "set null",
        }
    }
}

/// A `references` clause: the target table and columns, and the actions on delete and update.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct ReferencesNode {
    /// The referenced table.
    pub table: TableNode,
    /// The referenced columns.
    pub columns: Vec<ColumnNode>,
    /// The `on delete` action.
    pub on_delete: Option<OnModifyForeignAction>,
    /// The `on update` action.
    pub on_update: Option<OnModifyForeignAction>,
}
