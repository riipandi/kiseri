//! Mirrors Kysely's `operation-node/aggregate-function-node.ts`.

use super::{ExpressionNode, OrderByNode, OverNode, WhereNode};

/// An aggregate function call with its modifiers:
/// `name([distinct ]args[ order by ..])[ within group (order by ..)][ filter(where ..)][ over(..)]`.
///
/// The name follows the rule of [`FunctionNode`](super::FunctionNode).
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct AggregateFunctionNode {
    /// The function name.
    pub func: String,
    /// The arguments, in order.
    pub aggregated: Vec<ExpressionNode>,
    /// Whether the arguments are `distinct`.
    pub distinct: bool,
    /// The `order by` inside the parentheses.
    pub order_by: Option<OrderByNode>,
    /// The `within group (order by ..)` clause.
    pub within_group: Option<OrderByNode>,
    /// The `filter(where ..)` condition.
    pub filter: Option<WhereNode>,
    /// The `over(..)` window.
    pub over: Option<OverNode>,
}
