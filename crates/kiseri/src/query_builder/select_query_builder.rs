//! Mirrors Kysely's `query-builder/select-query-builder.ts`.

use super::{QueryContext, execute_methods, keep, parse_selections, where_methods};
use crate::operation_node::{
    ExpressionNode, FromNode, GroupByItemNode, GroupByNode, HavingNode, JoinNode, JoinType, LimitNode, OffsetNode,
    OrderByNode, RootNode, SelectModifier, SelectModifierNode, SelectQueryNode,
};
use crate::parser::binary_operation_parser::{and_condition, parse_referential_comparison, parse_value_comparison};
use crate::parser::join_parser::{parse_onless_join, parse_single_on_join};
use crate::parser::order_by_parser::IntoOrderBy;
use crate::parser::reference_parser::{IntoNames, IntoReference, parse_string_reference};
use crate::parser::select_parser::{parse_select_all, parse_select_all_from};
use crate::parser::table_parser::parse_aliased_table;
use crate::parser::value_parser::{IntoOperand, parse_value};
use crate::query_id::QueryId;
use crate::{CompiledQuery, Error, Expression, ExpressionBuilder, Op, Result};

/// Builds a `select` query.
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri::dialect::postgres::PostgresDialect;
///
/// let db = Kiseri::new(PostgresDialect::compile_only());
/// let query = db
///     .select_from("wizard")
///     .select(["id", "first_name"])
///     .where_("house_id", "in", [1, 2])
///     .where_("last_name", "like", "P%")
///     .limit(10)
///     .compile()?;
/// assert_eq!(
///     query.sql,
///     r#"select "id", "first_name" from "wizard" where "house_id" in ($1, $2) and "last_name" like $3 limit $4"#
/// );
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct SelectQueryBuilder {
    context: QueryContext,
    node: SelectQueryNode,
    error: Option<Error>,
    query_id: QueryId,
}

impl SelectQueryBuilder {
    pub(crate) fn new(context: QueryContext, from: &str) -> Self {
        let (froms, error) = match parse_aliased_table(from) {
            Ok(table) => (vec![table], None),
            Err(error) => (Vec::new(), Some(error)),
        };
        Self {
            context,
            node: SelectQueryNode {
                from: Some(FromNode { froms }),
                front_modifiers: Vec::new(),
                selections: Vec::new(),
                joins: Vec::new(),
                group_by: None,
                order_by: None,
                where_: None,
                limit: None,
                offset: None,
                having: None,
            },
            error,
            query_id: QueryId::new(),
        }
    }

    /// Adds columns to the selection: one name or a list, each `column`, `table.column`, or either
    /// followed by ` as alias`.
    ///
    /// ```
    /// # use kiseri::Kiseri;
    /// # use kiseri::dialect::postgres::PostgresDialect;
    /// # let db = Kiseri::new(PostgresDialect::compile_only());
    /// let query = db.select_from("wizard as w").select(["w.first_name", "w.last_name as surname"]).compile()?;
    /// assert_eq!(query.sql, r#"select "w"."first_name", "w"."last_name" as "surname" from "wizard" as "w""#);
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    pub fn select(mut self, selections: impl IntoNames) -> Self {
        if let Some(selections) = keep(&mut self.error, parse_selections(selections)) {
            self.node.selections.extend(selections);
        }
        self
    }

    /// Selects every column: `select *`.
    ///
    /// Since v0.1.0.
    pub fn select_all(mut self) -> Self {
        self.node.selections.push(parse_select_all());
        self
    }

    /// Selects every column of one table: `select "wizard".*`. `table` is `table` or
    /// `schema.table`.
    ///
    /// Since v0.1.0.
    pub fn select_all_from(mut self, table: &str) -> Self {
        if let Some(selection) = keep(&mut self.error, parse_select_all_from(table)) {
            self.node.selections.push(selection);
        }
        self
    }

    /// Makes the query `select distinct`.
    ///
    /// Since v0.1.0.
    pub fn distinct(mut self) -> Self {
        self.node.front_modifiers.push(SelectModifierNode {
            modifier: SelectModifier::Distinct,
        });
        self
    }

    /// Adds `inner join table on lhs = rhs`. `table` may carry an alias (`"house as h"`); `lhs`
    /// and `rhs` are column references.
    ///
    /// ```
    /// # use kiseri::Kiseri;
    /// # use kiseri::dialect::postgres::PostgresDialect;
    /// # let db = Kiseri::new(PostgresDialect::compile_only());
    /// let query = db
    ///     .select_from("wizard as w")
    ///     .inner_join("house as h", "h.id", "w.house_id")
    ///     .select(["w.first_name", "h.name as house"])
    ///     .compile()?;
    /// assert_eq!(
    ///     query.sql,
    ///     r#"select "w"."first_name", "h"."name" as "house" from "wizard" as "w" inner join "house" as "h" on "h"."id" = "w"."house_id""#
    /// );
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    pub fn inner_join(self, table: &str, lhs: &str, rhs: &str) -> Self {
        self.join(parse_single_on_join(JoinType::InnerJoin, table, lhs, rhs))
    }

    /// Adds `left join table on lhs = rhs`, like [`inner_join`](Self::inner_join).
    ///
    /// Since v0.1.0.
    pub fn left_join(self, table: &str, lhs: &str, rhs: &str) -> Self {
        self.join(parse_single_on_join(JoinType::LeftJoin, table, lhs, rhs))
    }

    /// Adds `right join table on lhs = rhs`, like [`inner_join`](Self::inner_join).
    ///
    /// Since v0.1.0.
    pub fn right_join(self, table: &str, lhs: &str, rhs: &str) -> Self {
        self.join(parse_single_on_join(JoinType::RightJoin, table, lhs, rhs))
    }

    /// Adds `full join table on lhs = rhs`, like [`inner_join`](Self::inner_join).
    ///
    /// Since v0.1.0.
    pub fn full_join(self, table: &str, lhs: &str, rhs: &str) -> Self {
        self.join(parse_single_on_join(JoinType::FullJoin, table, lhs, rhs))
    }

    /// Adds `cross join table`.
    ///
    /// Since v0.1.0.
    pub fn cross_join(self, table: &str) -> Self {
        self.join(parse_onless_join(JoinType::CrossJoin, table))
    }

    fn join(mut self, join: Result<JoinNode>) -> Self {
        if let Some(join) = keep(&mut self.error, join) {
            self.node.joins.push(join);
        }
        self
    }

    /// Adds a condition `lhs op rhs` to the `having` clause, joined to the earlier ones with `and`.
    /// `rhs` is read as in [`where_`](Self::where_).
    ///
    /// Since v0.1.0.
    pub fn having(
        self,
        lhs: impl IntoReference,
        op: impl TryInto<Op, Error: Into<Error>>,
        rhs: impl IntoOperand,
    ) -> Self {
        let condition = parse_value_comparison(lhs, op, rhs);
        self.and_having(condition)
    }

    /// Adds a condition `lhs op rhs` to the `having` clause where `rhs` is a column.
    ///
    /// Since v0.1.0.
    pub fn having_ref(
        self,
        lhs: impl IntoReference,
        op: impl TryInto<Op, Error: Into<Error>>,
        rhs: impl IntoReference,
    ) -> Self {
        let condition = parse_referential_comparison(lhs, op, rhs);
        self.and_having(condition)
    }

    /// Adds the condition the closure builds to the `having` clause.
    ///
    /// Since v0.1.0.
    pub fn having_expr(self, build: impl FnOnce(&ExpressionBuilder) -> Expression) -> Self {
        let condition = build(&ExpressionBuilder::new(self.context.clone())).into_node();
        self.and_having(condition)
    }

    fn and_having(mut self, condition: Result<ExpressionNode>) -> Self {
        if let Some(condition) = keep(&mut self.error, condition) {
            let existing = self.node.having.take().map(|n| n.having);
            self.node.having = Some(HavingNode {
                having: and_condition(existing, condition),
            });
        }
        self
    }

    /// Adds columns to the `group by` clause: one name or a list of references.
    ///
    /// Since v0.1.0.
    pub fn group_by(mut self, columns: impl IntoNames) -> Self {
        let items = columns
            .into_names()
            .iter()
            .map(|name| {
                parse_string_reference(name).map(|reference| GroupByItemNode {
                    group_by: ExpressionNode::Reference(reference),
                })
            })
            .collect::<Result<Vec<_>>>();
        if let Some(items) = keep(&mut self.error, items) {
            match &mut self.node.group_by {
                Some(group_by) => group_by.items.extend(items),
                None => self.node.group_by = Some(GroupByNode { items }),
            }
        }
        self
    }

    /// Adds a sort key to the `order by` clause: a column or expression, or a pair of one and
    /// a direction. A bare key sorts in the database's default order.
    ///
    /// ```
    /// # use kiseri::{Kiseri, OrderByDirection};
    /// # use kiseri::dialect::postgres::PostgresDialect;
    /// # let db = Kiseri::new(PostgresDialect::compile_only());
    /// let query = db
    ///     .select_from("wizard")
    ///     .select_all()
    ///     .order_by("last_name")
    ///     .order_by(("first_name", "desc"))
    ///     .order_by(("id", OrderByDirection::Asc))
    ///     .compile()?;
    /// assert_eq!(
    ///     query.sql,
    ///     r#"select * from "wizard" order by "last_name", "first_name" desc, "id" asc"#
    /// );
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    pub fn order_by(mut self, sort: impl IntoOrderBy) -> Self {
        if let Some(item) = keep(&mut self.error, sort.into_order_by()) {
            match &mut self.node.order_by {
                Some(order_by) => order_by.items.push(item),
                None => self.node.order_by = Some(OrderByNode { items: vec![item] }),
            }
        }
        self
    }

    /// Sets the row limit, bound as a parameter.
    ///
    /// Since v0.1.0.
    pub fn limit(mut self, limit: impl Into<i64>) -> Self {
        self.node.limit = Some(LimitNode {
            limit: parse_value(limit.into()),
        });
        self
    }

    /// Sets the number of rows to skip, bound as a parameter.
    ///
    /// Since v0.1.0.
    pub fn offset(mut self, offset: impl Into<i64>) -> Self {
        self.node.offset = Some(OffsetNode {
            offset: parse_value(offset.into()),
        });
        self
    }

    /// Compiles the query to SQL text and parameters, or returns the first input error.
    ///
    /// Since v0.1.0.
    pub fn compile(&self) -> Result<CompiledQuery> {
        let root = RootNode::Select(Box::new(self.node.clone()));
        self.context.compile(&self.error, root, self.query_id)
    }

    /// The query as a subquery node, or the first input error.
    pub(crate) fn into_node(self) -> Result<ExpressionNode> {
        match self.error {
            Some(error) => Err(error),
            None => Ok(ExpressionNode::SelectQuery(Box::new(self.node))),
        }
    }
}

where_methods!(SelectQueryBuilder);

execute_methods!(SelectQueryBuilder);
