//! Mirrors Kysely's `expression/expression-builder.ts`, for comparisons, `and`, `or`, `not`,
//! `exists`, references, values, and subqueries.

use crate::operation_node::{
    AndNode, BinaryOperationNode, CastNode, ExpressionNode, Op, OperatorNode, ParensNode, UnaryOperationNode,
};
use crate::parser::binary_operation_parser::{
    Combinator, parse_filter_list, parse_referential_comparison, parse_value_comparison,
};
use crate::parser::data_type_parser::IntoDataType;
use crate::parser::reference_parser::{IntoReference, parse_string_reference};
use crate::parser::table_parser::IntoTable;
use crate::parser::value_parser::{IntoOperand, parse_safe_immediate_value};
use crate::query_builder::{
    CaseBuilder, FunctionModule, JsonOp, JsonPathBuilder, QueryContext, SearchedCase, SelectQueryBuilder, SimpleCase,
};
use crate::{Error, Expression, Result, Value};

/// Builds conditions and values for the closures of `and_where_expr`, `having_expr`, and friends.
///
/// Kysely's `eb` is also a function (`eb('a', '=', 1)`); here that call is [`cmp`](Self::cmp).
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri_sqlite::SqliteDialect;
///
/// let db = Kiseri::new(SqliteDialect::compile_only());
/// let query = db
///     .select_from("wizard")
///     .select("first_name")
///     .and_where_expr(|eb| {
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

    /// A JSON column and the steps into it: `eb.ref_json("profile", JsonOp::ArrowText).key("auth")`.
    /// Kysely's `eb.ref(column, operator)`; see [`JsonOp`](crate::JsonOp) for the four operators.
    ///
    /// Since v0.1.0.
    pub fn ref_json(&self, column: &str, op: JsonOp) -> JsonPathBuilder {
        JsonPathBuilder::new(column, op)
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

    /// `(expression)`. An expression that already has parentheses is returned as it is.
    ///
    /// Kysely's `parens(lhs, op, rhs)` is `parens(eb.cmp(lhs, op, rhs))` here.
    ///
    /// ```
    /// use kiseri::Kiseri;
    /// use kiseri_sqlite::SqliteDialect;
    ///
    /// let db = Kiseri::new(SqliteDialect::compile_only());
    /// let query = db
    ///     .select_from("spell")
    ///     .select("name")
    ///     .and_where_expr(|eb| eb.cmp(eb.parens(eb.cmp("power", "+", 1)), ">", 10))
    ///     .compile()?;
    /// assert_eq!(query.sql, r#"select "name" from "spell" where ("power" + ?) > ?"#);
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    pub fn parens(&self, expression: impl Into<Expression>) -> Expression {
        Expression::from_result(expression.into().into_node().map(|node| match node {
            node @ ExpressionNode::Parens(_) => node,
            node => ExpressionNode::Parens(ParensNode { node: Box::new(node) }),
        }))
    }

    /// `expression between start and end`, both bounds bound as parameters.
    ///
    /// ```
    /// use kiseri::Kiseri;
    /// use kiseri_postgres::PostgresDialect;
    ///
    /// let db = Kiseri::new(PostgresDialect::compile_only());
    /// let query = db
    ///     .select_from("wizard")
    ///     .select("first_name")
    ///     .and_where_expr(|eb| eb.between("birth_year", 1970, 1980))
    ///     .compile()?;
    /// assert_eq!(query.sql, r#"select "first_name" from "wizard" where "birth_year" between $1 and $2"#);
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    pub fn between(
        &self,
        expression: impl IntoReference,
        start: impl IntoOperand,
        end: impl IntoOperand,
    ) -> Expression {
        Expression::from_result(between(Op::Between, expression, start, end))
    }

    /// `expression between symmetric start and end`, which accepts the bounds in either order.
    /// SQLite has no `between symmetric`, so `compile()` fails there with
    /// [`Error::UnsupportedClause`].
    ///
    /// Since v0.1.0.
    pub fn between_symmetric(
        &self,
        expression: impl IntoReference,
        start: impl IntoOperand,
        end: impl IntoOperand,
    ) -> Expression {
        Expression::from_result(between(Op::BetweenSymmetric, expression, start, end))
    }

    /// `cast(expression as data_type)`. `data_type` is one of the types a column may have
    /// (`"integer"`, `"double precision"`, `"varchar(255)"`, ...), checked as in `add_column`, or
    /// an [`Expression`] such as `sql::raw("int4range")`.
    ///
    /// ```
    /// use kiseri::Kiseri;
    /// use kiseri_postgres::PostgresDialect;
    ///
    /// let db = Kiseri::new(PostgresDialect::compile_only());
    /// let query = db
    ///     .select_from("artifact")
    ///     .select_expr(|eb| [eb.cast("price", "double precision").as_("price")])
    ///     .compile()?;
    /// assert_eq!(query.sql, r#"select cast("price" as double precision) as "price" from "artifact""#);
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    pub fn cast(&self, expression: impl IntoReference, data_type: impl IntoDataType) -> Expression {
        Expression::from_result(expression.into_reference().and_then(|node| {
            Ok(ExpressionNode::Cast(CastNode {
                node: Box::new(node),
                data_type: Box::new(data_type.into_data_type()?),
            }))
        }))
    }

    /// Starts a function call: `eb.fn_().count("id")`, `eb.fn_().call("upper", ["name"])`. The
    /// trailing underscore is because `fn` is a keyword.
    ///
    /// Since v0.1.0.
    pub fn fn_(&self) -> FunctionModule {
        FunctionModule::new(self.context.clone())
    }

    /// Starts a `case when condition then result .. end` expression.
    ///
    /// Since v0.1.0.
    pub fn case(&self) -> CaseBuilder<SearchedCase> {
        CaseBuilder::new(self.context.clone(), None)
    }

    /// Starts a `case value when other then result .. end` expression: Kysely's `eb.case(value)`.
    /// `value` is a column or an [`Expression`], and each `when` takes a value to compare with.
    ///
    /// ```
    /// use kiseri::Kiseri;
    /// use kiseri_sqlite::SqliteDialect;
    ///
    /// let db = Kiseri::new(SqliteDialect::compile_only());
    /// let query = db
    ///     .select_from("wizard")
    ///     .select_expr(|eb| [eb.case_value("house_id").when(1).then("lion").else_("other").end().as_("mascot")])
    ///     .compile()?;
    /// assert_eq!(
    ///     query.sql,
    ///     r#"select case "house_id" when ? then ? else ? end as "mascot" from "wizard""#
    /// );
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    pub fn case_value(&self, value: impl IntoReference) -> CaseBuilder<SimpleCase> {
        CaseBuilder::new(self.context.clone(), Some(value.into_reference()))
    }

    /// Starts a subquery on `table`: a name, or a subquery with its alias.
    ///
    /// Since v0.1.0.
    pub fn select_from(&self, table: impl IntoTable) -> SelectQueryBuilder {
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

fn between(
    operator: Op,
    expression: impl IntoReference,
    start: impl IntoOperand,
    end: impl IntoOperand,
) -> Result<ExpressionNode> {
    Ok(ExpressionNode::BinaryOperation(BinaryOperationNode {
        left_operand: Box::new(expression.into_reference()?),
        operator: OperatorNode { operator },
        right_operand: Box::new(ExpressionNode::And(AndNode {
            left: Box::new(start.into_operand()?),
            right: Box::new(end.into_operand()?),
        })),
    }))
}

fn unary(operator: Op, operand: impl IntoReference) -> Result<ExpressionNode> {
    Ok(ExpressionNode::UnaryOperation(UnaryOperationNode {
        operator: OperatorNode { operator },
        operand: Box::new(operand.into_reference()?),
    }))
}
