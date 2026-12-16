//! Mirrors Kysely's `query-builder/aggregate-function-builder.ts`.

use super::{OverBuilder, QueryContext, keep};
use crate::operation_node::{AggregateFunctionNode, ExpressionNode, OrderByNode, WhereNode};
use crate::parser::binary_operation_parser::{and_condition, parse_referential_comparison, parse_value_comparison};
use crate::parser::order_by_parser::IntoOrderBy;
use crate::parser::reference_parser::IntoReference;
use crate::parser::value_parser::IntoOperand;
use crate::{AliasedExpression, Error, Expression, ExpressionBuilder, Op, Result};

/// An aggregate function call that takes modifiers: `distinct`, an `order by` inside the
/// parentheses, `within group`, `filter(where ..)`, and a window with `over`.
///
/// It comes from [`FunctionModule`](super::FunctionModule) (`eb.fn_().count("id")`), and stands
/// where a reference or a value does: a `having` or `order_by` key, the left side of a
/// comparison, an argument of another function, or, once it has an alias from
/// [`as_`](Self::as_), a selection.
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri_postgres::PostgresDialect;
///
/// let db = Kiseri::new(PostgresDialect::compile_only());
/// let query = db
///     .select_from("wizard")
///     .select("house_id")
///     .select_expr(|eb| {
///         [eb.fn_()
///             .count("id")
///             .filter_where("year", ">", 3)
///             .as_("seniors")]
///     })
///     .group_by("house_id")
///     .having_expr(|eb| eb.cmp(eb.fn_().count_all(), ">", 1))
///     .compile()?;
/// assert_eq!(
///     query.sql,
///     concat!(
///         r#"select "house_id", count("id") filter(where "year" > $1) as "seniors" "#,
///         r#"from "wizard" group by "house_id" having count(*) > $2"#
///     )
/// );
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct AggregateFunctionBuilder {
    context: QueryContext,
    node: AggregateFunctionNode,
    error: Option<Error>,
}

impl AggregateFunctionBuilder {
    pub(crate) fn new(context: QueryContext, func: &str, aggregated: Result<Vec<ExpressionNode>>) -> Self {
        let mut error = None;
        let aggregated = keep(&mut error, aggregated).unwrap_or_default();
        Self {
            context,
            node: AggregateFunctionNode {
                func: func.to_owned(),
                aggregated,
                distinct: false,
                order_by: None,
                within_group: None,
                filter: None,
                over: None,
            },
            error,
        }
    }

    /// Gives the call an alias, for `select_expr`: `count("id") as "alias"`.
    ///
    /// Since v0.1.0.
    pub fn as_(self, alias: &str) -> AliasedExpression {
        AliasedExpression::new(self.into_node(), alias)
    }

    /// Writes `distinct` before the arguments: `count(distinct "id")`.
    ///
    /// Since v0.1.0.
    pub fn distinct(mut self) -> Self {
        self.node.distinct = true;
        self
    }

    /// Adds a sort key to the `order by` inside the parentheses, as in
    /// `string_agg("first_name", ',' order by "first_name" desc)`. It takes the same keys as
    /// [`order_by`](super::SelectQueryBuilder::order_by).
    ///
    /// Since v0.1.0.
    pub fn order_by(mut self, sort: impl IntoOrderBy) -> Self {
        let item = sort.into_order_by();
        push_order_by(&mut self.error, &mut self.node.order_by, item);
        self
    }

    /// Adds a sort key to the `within group (order by ..)` clause, as in
    /// `percentile_cont(0.5) within group (order by "price")`. SQLite has no `within group`, so
    /// `compile()` fails there with [`Error::UnsupportedClause`].
    ///
    /// Since v0.1.0.
    pub fn within_group_order_by(mut self, sort: impl IntoOrderBy) -> Self {
        let item = sort.into_order_by();
        push_order_by(&mut self.error, &mut self.node.within_group, item);
        self
    }

    /// Adds the condition `lhs op rhs` to the `filter(where ..)` clause, joined to the earlier
    /// ones with `and`. `rhs` is read as in
    /// [`and_where`](super::SelectQueryBuilder::and_where).
    ///
    /// Since v0.1.0.
    pub fn filter_where(
        self,
        lhs: impl IntoReference,
        op: impl TryInto<Op, Error: Into<Error>>,
        rhs: impl IntoOperand,
    ) -> Self {
        self.push_filter(parse_value_comparison(lhs, op, rhs))
    }

    /// Adds the condition `lhs op rhs` to the `filter(where ..)` clause where `rhs` is a column.
    ///
    /// Since v0.1.0.
    pub fn filter_where_ref(
        self,
        lhs: impl IntoReference,
        op: impl TryInto<Op, Error: Into<Error>>,
        rhs: impl IntoReference,
    ) -> Self {
        self.push_filter(parse_referential_comparison(lhs, op, rhs))
    }

    /// Adds the condition the closure builds to the `filter(where ..)` clause.
    ///
    /// Since v0.1.0.
    pub fn filter_where_expr(self, build: impl FnOnce(&ExpressionBuilder) -> Expression) -> Self {
        let condition = build(&ExpressionBuilder::new(self.context.clone())).into_node();
        self.push_filter(condition)
    }

    /// Makes the call a window function: `over(partition by .. order by ..)`. The closure takes
    /// an [`OverBuilder`]; `|over| over` gives the empty window `over()`.
    ///
    /// Since v0.1.0.
    pub fn over(mut self, build: impl FnOnce(OverBuilder) -> OverBuilder) -> Self {
        if let Some(over) = keep(&mut self.error, build(OverBuilder::default()).into_node()) {
            self.node.over = Some(over);
        }
        self
    }

    fn push_filter(mut self, condition: Result<ExpressionNode>) -> Self {
        if let Some(condition) = keep(&mut self.error, condition) {
            let existing = self.node.filter.take().map(|n| n.where_);
            self.node.filter = Some(WhereNode {
                where_: and_condition(existing, condition),
            });
        }
        self
    }

    /// The call as an expression node, or the first input error.
    pub(crate) fn into_node(self) -> Result<ExpressionNode> {
        match self.error {
            Some(error) => Err(error),
            None => Ok(ExpressionNode::AggregateFunction(Box::new(self.node))),
        }
    }
}

fn push_order_by(
    error: &mut Option<Error>,
    target: &mut Option<OrderByNode>,
    item: Result<crate::operation_node::OrderByItemNode>,
) {
    if let Some(item) = keep(error, item) {
        match target {
            Some(order_by) => order_by.items.push(item),
            None => *target = Some(OrderByNode { items: vec![item] }),
        }
    }
}

impl IntoReference for AggregateFunctionBuilder {
    type Operand = crate::table::Untyped;

    fn into_reference(self) -> Result<ExpressionNode> {
        self.into_node()
    }
}

impl IntoOperand for AggregateFunctionBuilder {
    fn into_operand(self) -> Result<ExpressionNode> {
        self.into_node()
    }
}

impl From<AggregateFunctionBuilder> for Expression {
    fn from(builder: AggregateFunctionBuilder) -> Self {
        Expression::from_result(builder.into_node())
    }
}
