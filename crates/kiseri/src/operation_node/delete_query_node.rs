//! Mirrors Kysely's `operation-node/delete-query-node.ts`.

use super::{FromNode, JoinNode, ReturningNode, UsingNode, WhereNode};

/// A `delete` query.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct DeleteQueryNode {
    /// The `from` clause naming the table deleted from.
    pub from: FromNode,
    /// The `using` clause.
    pub using: Option<UsingNode>,
    /// The joins that follow `using`; empty unless `using` is set.
    pub joins: Vec<JoinNode>,
    /// The `where` clause.
    pub where_: Option<WhereNode>,
    /// The `returning` clause.
    pub returning: Option<ReturningNode>,
}
