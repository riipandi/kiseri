//! Mirrors Kysely's `expression/expression-builder.ts`, for comparisons, `and`, `or`, `not`,
//! `exists`, references, values, and subqueries.

use crate::operation_node::{ExpressionNode, Op, OperatorNode, UnaryOperationNode};
use crate::parser::binary_operation_parser::{
    Combinator, parse_filter_list, parse_referential_comparison, parse_value_comparison,
};
use crate::parser::reference_parser::{IntoReference, parse_string_reference};
use crate::parser::value_parser::{IntoOperand, parse_safe_immediate_value};
use crate::query_builder::{QueryContext, SelectQueryBuilder};
use crate::{Error, Expression, Result, Value};

/// Builds conditions and values for the closures of `where_expr`, `having_expr`, and friends.
///
/// Kysely's `eb` is also a function (`eb('a', '=', 1)`); here that call is [`cmp`](Self::cmp).
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri::dialect::sqlite::SqliteDialect;
///
/// let db = Kiseri::new(SqliteDialect::compile_only());
/// let query = db
///     .select_from("wizard")
///     .select("first_name")
///     .where_expr(|eb| {
///         eb.or([
///             eb.cmp("first_name", "=", "Harry"),
///             eb.and([eb.cmp("house_id", "=", 1), eb.cmp("last_name", "like", "Gr%")]),
///         ])
///     })
///     .compile()?;
/// assert_eq!(
///     query.sql,
///     r#"select "first_name" from "wizard" where ("first_name" = ? or ("house_id" = ? and "last_name" like ?))"#
/// );
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct ExpressionBuilder {
    context: QueryContext,
}

impl ExpressionBuilder {
    pub(crate) fn new(context: QueryContext) -> Self {
        Self { context }
    }

    /// `lhs op rhs`, with `rhs` a value, a list, an optional value, an expression, or a subquery.
    ///
    /// `op` is an [`Op`] or its SQL spelling. An empty list with `in` is `1 = 0`, and `= None` is
    /// `is null`.
    ///
    /// Since v0.1.0.
    pub fn cmp(
        &self,
        lhs: impl IntoReference,
        op: impl TryInto<Op, Error: Into<Error>>,
        rhs: impl IntoOperand,
    ) -> Expression {
        Expression::from_result(parse_value_comparison(lhs, op, rhs))
    }

    /// `lhs op rhs` with `rhs` read as a column, as in `eb.cmp_ref("h.id", "=", "w.house_id")`.
    ///
    /// Since v0.1.0.
    pub fn cmp_ref(
        &self,
        lhs: impl IntoReference,
        op: impl TryInto<Op, Error: Into<Error>>,
        rhs: impl IntoReference,
    ) -> Expression {
        Expression::from_result(parse_referential_comparison(lhs, op, rhs))
    }

    /// The conditions joined by `and`, in parentheses when there is more than one. An empty list
    /// is `1 = 1`.
    ///
    /// Since v0.1.0.
    pub fn and(&self, expressions: impl IntoIterator<Item = Expression>) -> Expression {
        Expression::from_result(combine(expressions, Combinator::And))
    }

    /// The conditions joined by `or`, in parentheses when there is more than one. An empty list
    /// is `1 = 0`.
    ///
    /// Since v0.1.0.
    pub fn or(&self, expressions: impl IntoIterator<Item = Expression>) -> Expression {
        Expression::from_result(combine(expressions, Combinator::Or))
    }

    /// `not expression`.
    ///
    /// Since v0.1.0.
    pub fn not(&self, expression: impl IntoReference) -> Expression {
        Expression::from_result(unary(Op::Not, expression))
    }

    /// `exists expression`, usually over a subquery from [`select_from`](Self::select_from).
    ///
    /// Since v0.1.0.
    pub fn exists(&self, expression: impl IntoReference) -> Expression {
        Expression::from_result(unary(Op::Exists, expression))
    }

    /// A column reference: `column`, `table.column`, or `schema.table.column`.
    ///
    /// Since v0.1.0.
    pub fn ref_(&self, reference: &str) -> Expression {
        Expression::from_result(parse_string_reference(reference).map(ExpressionNode::Reference))
    }

    /// A value bound as a parameter.
    ///
    /// Since v0.1.0.
    pub fn val(&self, value: impl IntoOperand) -> Expression {
        Expression::from_result(value.into_operand())
    }

    /// A number, boolean, or `null` written into the SQL text. Text and bytes are not accepted
    /// because a string literal is not safe to inline; use [`val`](Self::val) for them.
    ///
    /// Since v0.1.0.
    pub fn lit(&self, value: impl Into<Value>) -> Expression {
        Expression::from_result(parse_safe_immediate_value(value.into()))
    }

    /// Starts a subquery on `table`.
    ///
    /// Since v0.1.0.
    pub fn select_from(&self, table: &str) -> SelectQueryBuilder {
        SelectQueryBuilder::new(self.context.clone(), table)
    }
}

fn combine(expressions: impl IntoIterator<Item = Expression>, combinator: Combinator) -> Result<ExpressionNode> {
    let nodes = expressions
        .into_iter()
        .map(Expression::into_node)
        .collect::<Result<Vec<_>>>()?;
    Ok(parse_filter_list(nodes, combinator))
}

fn unary(operator: Op, operand: impl IntoReference) -> Result<ExpressionNode> {
    Ok(ExpressionNode::UnaryOperation(UnaryOperationNode {
        operator: OperatorNode { operator },
        operand: Box::new(operand.into_reference()?),
    }))
}
