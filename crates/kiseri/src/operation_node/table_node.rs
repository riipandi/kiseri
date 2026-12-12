//! Mirrors Kysely's `operation-node/table-node.ts`.

use super::SchemableIdentifierNode;

/// A table name with an optional schema.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct TableNode {
    /// The table name.
    pub table: SchemableIdentifierNode,
}
