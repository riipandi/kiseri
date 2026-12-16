//! Mirrors Kysely's `parser/set-operation-parser.ts`.

use crate::operation_node::ExpressionNode;
use crate::{Expression, ExpressionBuilder, Result};

/// What may follow `union`, `intersect`, and `except`: a subquery, an [`Expression`] such as
/// `eb.parens(..)`, an array or `Vec` of these (one set operation each), or a closure over an
/// [`ExpressionBuilder`] that returns any of them. A closure's parameter needs its type,
/// `|eb: &ExpressionBuilder|`, because the compiler cannot infer it through this trait.
///
/// Each operand is a query; a `&str` is not one.
///
/// Since v0.1.0.
pub trait IntoSetOperands {
    /// Parses the operands into nodes, or returns the first error they carry.
    fn into_set_operands(self, eb: &ExpressionBuilder) -> Result<Vec<ExpressionNode>>;
}

impl IntoSetOperands for Expression {
    fn into_set_operands(self, _eb: &ExpressionBuilder) -> Result<Vec<ExpressionNode>> {
        Ok(vec![self.into_node()?])
    }
}

impl IntoSetOperands for crate::query_builder::SelectQueryBuilder {
    fn into_set_operands(self, eb: &ExpressionBuilder) -> Result<Vec<ExpressionNode>> {
        Expression::from(self).into_set_operands(eb)
    }
}

impl<T: Into<Expression>, const N: usize> IntoSetOperands for [T; N] {
    fn into_set_operands(self, _eb: &ExpressionBuilder) -> Result<Vec<ExpressionNode>> {
        self.into_iter().map(|operand| operand.into().into_node()).collect()
    }
}

impl<T: Into<Expression>> IntoSetOperands for Vec<T> {
    fn into_set_operands(self, _eb: &ExpressionBuilder) -> Result<Vec<ExpressionNode>> {
        self.into_iter().map(|operand| operand.into().into_node()).collect()
    }
}

impl<F, R> IntoSetOperands for F
where
    F: FnOnce(&ExpressionBuilder) -> R,
    R: IntoSetOperands,
{
    fn into_set_operands(self, eb: &ExpressionBuilder) -> Result<Vec<ExpressionNode>> {
        self(eb).into_set_operands(eb)
    }
}
