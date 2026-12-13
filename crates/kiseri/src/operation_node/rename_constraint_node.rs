//! Mirrors Kysely's `operation-node/rename-constraint-node.ts`.

use super::IdentifierNode;

/// A `rename constraint` alteration.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct RenameConstraintNode {
    /// The old name.
    pub old_name: IdentifierNode,
    /// The new name.
    pub new_name: IdentifierNode,
}
