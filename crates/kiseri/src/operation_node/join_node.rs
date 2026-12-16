//! Mirrors Kysely's `operation-node/join-node.ts`.

use super::{ExpressionNode, OnNode};

/// A join.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct JoinNode {
    /// The kind of join.
    pub join_type: JoinType,
    /// The joined table or subquery, possibly aliased.
    pub table: ExpressionNode,
    /// The `on` condition; a cross join has none.
    pub on: Option<OnNode>,
}

/// The kind of a join.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinType {
    /// `inner join`.
    InnerJoin,
    /// `left join`.
    LeftJoin,
    /// `right join`.
    RightJoin,
    /// `full join`.
    FullJoin,
    /// `cross join`.
    CrossJoin,
    /// `inner join lateral`.
    LateralInnerJoin,
    /// `left join lateral`.
    LateralLeftJoin,
    /// `cross join lateral`.
    LateralCrossJoin,
    /// `using`, the source of a `merge`.
    Using,
}
