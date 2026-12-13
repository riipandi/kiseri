//! Mirrors Kysely's `operation-node/drop-table-node.ts`.

use super::TableNode;

/// A `drop table` statement.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct DropTableNode {
    /// The table.
    pub table: TableNode,
    /// `temporary`.
    pub temporary: bool,
    /// `if exists`.
    pub if_exists: bool,
    /// `cascade`.
    pub cascade: bool,
}
