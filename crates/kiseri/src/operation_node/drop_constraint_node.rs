//! Mirrors Kysely's `operation-node/drop-constraint-node.ts`.

use super::IdentifierNode;

/// How `drop constraint` treats what depends on the constraint.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropConstraintModifier {
    /// `cascade`.
    Cascade,
    /// `restrict`.
    Restrict,
}

/// A `drop constraint` alteration.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct DropConstraintNode {
    /// The constraint name.
    pub constraint_name: IdentifierNode,
    /// `if exists`.
    pub if_exists: bool,
    /// `cascade` or `restrict`.
    pub modifier: Option<DropConstraintModifier>,
}
