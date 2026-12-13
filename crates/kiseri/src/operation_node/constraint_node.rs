//! Mirrors Kysely's `operation-node/constraint-node.ts`.

use super::{CheckConstraintNode, ForeignKeyConstraintNode, PrimaryKeyConstraintNode, UniqueConstraintNode};

/// A table constraint.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub enum ConstraintNode {
    /// A `primary key` constraint.
    PrimaryKey(PrimaryKeyConstraintNode),
    /// A `unique` constraint.
    Unique(UniqueConstraintNode),
    /// A `check` constraint.
    Check(CheckConstraintNode),
    /// A `foreign key` constraint.
    ForeignKey(ForeignKeyConstraintNode),
}
