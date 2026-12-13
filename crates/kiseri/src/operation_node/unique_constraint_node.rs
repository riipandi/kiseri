//! Mirrors Kysely's `operation-node/unique-constraint-node.ts`.

use super::{ColumnNode, IdentifierNode};

/// A `unique` table constraint.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct UniqueConstraintNode {
    /// The unique columns.
    pub columns: Vec<ColumnNode>,
    /// The constraint name.
    pub name: Option<IdentifierNode>,
    /// `nulls not distinct`.
    pub nulls_not_distinct: bool,
    /// `deferrable` or `not deferrable`; nothing when `None`.
    pub deferrable: Option<bool>,
    /// `initially deferred` or `initially immediate`; nothing when `None`.
    pub initially_deferred: Option<bool>,
}
