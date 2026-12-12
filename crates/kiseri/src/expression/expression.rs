//! Stands for Kysely's `Expression` and `ExpressionWrapper`.

use crate::Result;
use crate::operation_node::ExpressionNode;

/// A piece of SQL built by an [`ExpressionBuilder`](super::ExpressionBuilder) or a [`sql`](crate::sql)
/// helper: a condition, a column, a value, or raw SQL.
///
/// An input mistake made while building one (an unknown operator, a malformed reference) stays in
/// the expression and is returned by `compile()` of the query that uses it.
///
/// Since v0.1.0.
#[derive(Clone, Debug)]
pub struct Expression {
    node: Result<ExpressionNode>,
}

impl Expression {
    pub(crate) fn new(node: ExpressionNode) -> Self {
        Self { node: Ok(node) }
    }

    pub(crate) fn from_result(node: Result<ExpressionNode>) -> Self {
        Self { node }
    }

    pub(crate) fn into_node(self) -> Result<ExpressionNode> {
        self.node
    }
}
