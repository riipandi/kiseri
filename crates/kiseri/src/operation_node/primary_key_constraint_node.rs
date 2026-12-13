//! Mirrors Kysely's `operation-node/primary-key-constraint-node.ts`.

use super::{ColumnNode, IdentifierNode};

/// A `primary key` table constraint.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct PrimaryKeyConstraintNode {
    /// The key columns.
    pub columns: Vec<ColumnNode>,
    /// The constraint name.
    pub name: Option<IdentifierNode>,
    /// `deferrable` or `not deferrable`; nothing when `None`.
    pub deferrable: Option<bool>,
    /// `initially deferred` or `initially immediate`; nothing when `None`.
    pub initially_deferred: Option<bool>,
}
