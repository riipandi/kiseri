//! Mirrors Kysely's `operation-node/delete-query-node.ts`.

use super::{FromNode, JoinNode, LimitNode, OrderByNode, ReturningNode, UsingNode, WhereNode, WithNode};

/// A `delete` query.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct DeleteQueryNode {
    /// The `with` clause.
    pub with: Option<WithNode>,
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
    /// The `order by` clause, which follows `returning`.
    ///
    /// Since v0.3.0.
    pub order_by: Option<OrderByNode>,
    /// The `limit` clause.
    ///
    /// Since v0.3.0.
    pub limit: Option<LimitNode>,
}
