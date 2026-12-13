//! Mirrors Kysely's `operation-node/drop-column-node.ts`.

use super::ColumnNode;

/// A `drop column` alteration.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct DropColumnNode {
    /// The column.
    pub column: ColumnNode,
    /// `if exists`.
    pub if_exists: bool,
}
