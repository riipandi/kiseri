//! Mirrors Kysely's `operation-node/add-constraint-node.ts`.

use super::ConstraintNode;

/// An `add constraint` alteration.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct AddConstraintNode {
    /// The constraint.
    pub constraint: ConstraintNode,
}
