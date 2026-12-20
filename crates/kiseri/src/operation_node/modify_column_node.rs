//! Mirrors Kysely's `operation-node/modify-column-node.ts`.

use super::ColumnDefinitionNode;

/// A `modify column` alteration (MySQL and MariaDB).
///
/// Since v0.3.0.
#[derive(Clone, Debug, PartialEq)]
pub struct ModifyColumnNode {
    /// The column as it is after the alteration.
    pub column: ColumnDefinitionNode,
}
