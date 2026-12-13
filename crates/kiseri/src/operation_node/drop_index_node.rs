//! Mirrors Kysely's `operation-node/drop-index-node.ts`.

use super::{SchemableIdentifierNode, TableNode};

/// A `drop index` statement.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct DropIndexNode {
    /// The index name.
    pub name: SchemableIdentifierNode,
    /// The table after `on`.
    pub table: Option<TableNode>,
    /// `if exists`.
    pub if_exists: bool,
    /// `cascade`.
    pub cascade: bool,
}
