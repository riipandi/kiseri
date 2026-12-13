//! Mirrors Kysely's `operation-node/create-index-node.ts`.

use super::{ExpressionNode, IdentifierNode, RawNode, TableNode, WhereNode};

/// A `create index` statement.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct CreateIndexNode {
    /// The index name; never schema-qualified, since Postgres puts an index in its table's schema.
    pub name: IdentifierNode,
    /// The indexed table.
    pub table: Option<TableNode>,
    /// Columns (with an optional direction) and expressions.
    pub columns: Vec<ExpressionNode>,
    /// `unique`.
    pub unique: bool,
    /// The index type after `using`.
    pub using: Option<RawNode>,
    /// `if not exists`.
    pub if_not_exists: bool,
    /// The partial-index condition, written with immediate values.
    pub where_: Option<WhereNode>,
    /// `nulls not distinct`.
    pub nulls_not_distinct: bool,
}
