//! Mirrors Kysely's `operation-node/add-index-node.ts`.

use super::{ExpressionNode, IdentifierNode, RawNode};

/// An `add index` alteration of an `alter table` (MySQL and MariaDB).
///
/// Since v0.3.0.
#[derive(Clone, Debug, PartialEq)]
pub struct AddIndexNode {
    /// The index name.
    pub name: IdentifierNode,
    /// The indexed columns and expressions.
    pub columns: Vec<ExpressionNode>,
    /// Whether the index is `unique`.
    pub unique: bool,
    /// The index type of `using <type>`.
    pub using: Option<RawNode>,
}
