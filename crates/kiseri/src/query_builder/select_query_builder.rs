//! Mirrors Kysely's `query-builder/select-query-builder.ts`.

use super::{
    JoinBuilder, QueryContext, execute_methods, explain_methods, join_methods, keep, parse_selections, where_methods,
};
use crate::operation_node::{
    ExpressionNode, FromNode, GroupByItemNode, GroupByNode, HavingNode, JoinType, LimitNode, OffsetNode, OrderByNode,
    RootNode, SelectModifier, SelectModifierNode, SelectQueryNode, SelectionNode, SelectionNodeChild, SetOperationNode,
    SetOperator, WithNode,
};
use crate::parser::binary_operation_parser::{and_condition, parse_referential_comparison, parse_value_comparison};
use crate::parser::join_parser::parse_onless_join;
use crate::parser::order_by_parser::IntoOrderBy;
use crate::parser::reference_parser::{IntoArguments, IntoNames, IntoReference, parse_string_reference};
use crate::parser::select_parser::{parse_select_all, parse_select_all_from};
use crate::parser::set_operation_parser::IntoSetOperands;
use crate::parser::table_parser::IntoTable;
use crate::parser::value_parser::{IntoOperand, parse_value};
use crate::query_id::QueryId;
use crate::{AliasedExpression, CompiledQuery, Error, Expression, ExpressionBuilder, Op, Result};

/// Builds a `select` query.
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri_postgres::PostgresDialect;
///
/// let db = Kiseri::new(PostgresDialect::compile_only());
/// let query = db
///     .select_from("wizard")
///     .select(["id", "first_name"])
///     .and_where("house_id", "in", [1, 2])
///     .and_where("last_name", "like", "P%")
///     .limit(10)
///     .compile()?;
/// assert_eq!(
///     query.sql,
///     r#"select "id", "first_name" from "wizard" where "house_id" in ($1, $2) and "last_name" like $3 limit $4"#
/// );
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// Building a query does not run it, so the compiler warns when you drop a builder without using it.
/// Under `deny(unused_must_use)` that is an error:
///
/// ```compile_fail
/// #![deny(unused_must_use)]
/// fn read_wizards(db: &kiseri::Kiseri) {
///     db.select_from("wizard").select("id");
/// }
/// ```
///
/// Run or compile the query, or write `let _ =` when you mean to drop it:
///
/// ```
/// #![deny(unused_must_use)]
/// fn read_wizards(db: &kiseri::Kiseri) -> kiseri::Result<String> {
///     let _ = db.select_from("wizard").select("id");
///     Ok(db.select_from("wizard").select("id").compile()?.sql)
/// }
/// ```
///
/// Since v0.1.0.
#[must_use = "building a query does not run it; call `execute` or `compile`"]
#[derive(Clone)]
pub struct SelectQueryBuilder {
    context: QueryContext,
    node: SelectQueryNode,
    error: Option<Error>,
    query_id: QueryId,
}

impl SelectQueryBuilder {
    pub(crate) fn new(context: QueryContext, from: impl IntoTable) -> Self {
        let (froms, error) = match from.into_table() {
            Ok(table) => (vec![table], None),
            Err(error) => (Vec::new(), Some(error)),
        };
        Self::with_from(context, Some(FromNode { froms }), error)
    }

    /// A select with no `from` clause.
    pub(crate) fn new_no_from(context: QueryContext) -> Self {
        Self::with_from(context, None, None)
    }

    fn with_from(context: QueryContext, from: Option<FromNode>, error: Option<Error>) -> Self {
        Self {
            context,
            node: SelectQueryNode {
                with: None,
                from,
                distinct_on: Vec::new(),
                front_modifiers: Vec::new(),
                selections: Vec::new(),
                joins: Vec::new(),
                group_by: None,
                set_operations: Vec::new(),
                order_by: None,
                where_: None,
                limit: None,
                offset: None,
                having: None,
                end_modifiers: Vec::new(),
                raw_end_modifiers: Vec::new(),
                explain: None,
            },
            error,
            query_id: QueryId::new(),
        }
    }

    /// Starts the query with the `with` clause its creator carries.
    pub(crate) fn with_clause(mut self, with: Option<WithNode>, error: Option<Error>) -> Self {
        self.node.with = with;
        // The clause comes first in the SQL, so its error comes first too.
        self.error = error.or(self.error);
        self
    }

    /// Adds columns to the selection: one name or a list, each `column`, `table.column`, or either
    /// followed by ` as alias`.
    ///
    /// ```
    /// # use kiseri::Kiseri;
    /// # use kiseri_postgres::PostgresDialect;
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

    /// Adds the aliased expressions the closure returns to the selection: a subquery, raw SQL, or
    /// any [`Expression`], each with [`as_`](Expression::as_). The closure takes an
    /// [`ExpressionBuilder`] and returns an array, a `Vec`, or any other iterator, so one item is
    /// `[item]`.
    ///
    /// Selections keep the order of the calls, so `select` and `select_expr` mix in any order.
    ///
    /// ```
    /// # use kiseri::Kiseri;
    /// # use kiseri_postgres::PostgresDialect;
    /// # let db = Kiseri::new(PostgresDialect::compile_only());
    /// let query = db
    ///     .select_from("wizard")
    ///     .select("first_name")
    ///     .select_expr(|eb| {
    ///         [eb.select_from("spell")
    ///             .and_where_ref("spell.wizard_id", "=", "wizard.id")
    ///             .select("name")
    ///             .as_("spell_name")]
    ///     })
    ///     .and_where("first_name", "=", "Hermione")
    ///     .compile()?;
    /// assert_eq!(
    ///     query.sql,
    ///     r#"select "first_name", (select "name" from "spell" where "spell"."wizard_id" = "wizard"."id") as "spell_name" from "wizard" where "first_name" = $1"#
    /// );
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    pub fn select_expr<I>(mut self, build: impl FnOnce(&ExpressionBuilder) -> I) -> Self
    where
        I: IntoIterator<Item = AliasedExpression>,
    {
        for item in build(&ExpressionBuilder::new(self.context.clone())) {
            if let Some(alias) = keep(&mut self.error, item.into_alias_node()) {
                self.node.selections.push(SelectionNode {
                    selection: SelectionNodeChild::Alias(alias),
                });
            }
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

    /// Makes the query `select distinct on (..)`, which keeps the first row of each group of rows
    /// with the same values for the given expressions. The argument is an array, a `Vec`, or a
    /// tuple of references, as in [`IntoArguments`]: `["gender"]`; an empty list adds nothing.
    /// Order by the same expressions first to choose which row is first. SQLite has no
    /// `distinct on`, so `compile()` fails there with [`Error::UnsupportedClause`].
    ///
    /// ```
    /// # use kiseri::Kiseri;
    /// # use kiseri_postgres::PostgresDialect;
    /// # let db = Kiseri::new(PostgresDialect::compile_only());
    /// let query = db
    ///     .select_from("wizard")
    ///     .select(["house_id", "first_name"])
    ///     .distinct_on(["house_id"])
    ///     .order_by("house_id")
    ///     .order_by("year")
    ///     .compile()?;
    /// assert_eq!(
    ///     query.sql,
    ///     r#"select distinct on ("house_id") "house_id", "first_name" from "wizard" order by "house_id", "year""#
    /// );
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    pub fn distinct_on(mut self, selections: impl IntoArguments) -> Self {
        if let Some(nodes) = keep(&mut self.error, selections.into_arguments()) {
            self.node.distinct_on.extend(nodes);
        }
        self
    }

    /// Adds `for update` to the end of the query, which locks the selected rows against other
    /// writers until the transaction ends. The six row locks write their keyword in the order
    /// that Postgres reads (a lock strength, then `nowait` or `skip locked`) whatever order they
    /// are called in, and are Postgres only: `compile()` fails on SQLite with
    /// [`Error::UnsupportedClause`]. Postgres's `of table` list is not built.
    ///
    /// ```
    /// # use kiseri::Kiseri;
    /// # use kiseri_postgres::PostgresDialect;
    /// # let db = Kiseri::new(PostgresDialect::compile_only());
    /// let query = db
    ///     .select_from("wizard")
    ///     .select_all()
    ///     .and_where("house_id", "=", 1)
    ///     .skip_locked()
    ///     .for_update()
    ///     .compile()?;
    /// assert_eq!(
    ///     query.sql,
    ///     r#"select * from "wizard" where "house_id" = $1 for update skip locked"#
    /// );
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    pub fn for_update(self) -> Self {
        self.push_end_modifier(SelectModifier::ForUpdate)
    }

    /// Adds `for no key update`, a weaker `for update` that lets other transactions lock the same
    /// rows `for key share`. See [`for_update`](Self::for_update).
    ///
    /// Since v0.1.0.
    pub fn for_no_key_update(self) -> Self {
        self.push_end_modifier(SelectModifier::ForNoKeyUpdate)
    }

    /// Adds `for share`, which locks the selected rows against writers and lets other readers
    /// lock them too. See [`for_update`](Self::for_update).
    ///
    /// Since v0.1.0.
    pub fn for_share(self) -> Self {
        self.push_end_modifier(SelectModifier::ForShare)
    }

    /// Adds `for key share`, the weakest lock, which only blocks changes to the key. See
    /// [`for_update`](Self::for_update).
    ///
    /// Since v0.1.0.
    pub fn for_key_share(self) -> Self {
        self.push_end_modifier(SelectModifier::ForKeyShare)
    }

    /// Adds `skip locked`, which leaves out the rows another transaction has locked. See
    /// [`for_update`](Self::for_update).
    ///
    /// Since v0.1.0.
    pub fn skip_locked(self) -> Self {
        self.push_end_modifier(SelectModifier::SkipLocked)
    }

    /// Adds `nowait`, which fails at once when a row is locked instead of waiting. See
    /// [`for_update`](Self::for_update).
    ///
    /// Since v0.1.0.
    pub fn no_wait(self) -> Self {
        self.push_end_modifier(SelectModifier::NoWait)
    }

    fn push_end_modifier(mut self, modifier: SelectModifier) -> Self {
        self.node.end_modifiers.push(SelectModifierNode { modifier });
        self
    }

    /// Adds `cross join table`.
    ///
    /// Since v0.1.0.
    pub fn cross_join(self, table: impl IntoTable) -> Self {
        self.push_join(parse_onless_join(JoinType::CrossJoin, table))
    }

    /// Adds `inner join lateral table on ..` with the conditions the closure adds, which can
    /// refer to the tables before it. A lateral join with nothing to match on takes
    /// `|join| join.on_true()`. SQLite has no lateral join, so `compile()` fails there with
    /// [`Error::UnsupportedClause`].
    ///
    /// ```
    /// # use kiseri::Kiseri;
    /// # use kiseri_postgres::PostgresDialect;
    /// # let db = Kiseri::new(PostgresDialect::compile_only());
    /// let query = db
    ///     .select_from("wizard")
    ///     .inner_join_lateral(
    ///         db.select_from("spell")
    ///             .select("name")
    ///             .and_where_ref("spell.wizard_id", "=", "wizard.id")
    ///             .as_("s"),
    ///         |join| join.on_true(),
    ///     )
    ///     .select(["wizard.first_name", "s.name"])
    ///     .compile()?;
    /// assert_eq!(
    ///     query.sql,
    ///     concat!(
    ///         r#"select "wizard"."first_name", "s"."name" from "wizard" inner join lateral "#,
    ///         r#"(select "name" from "spell" where "spell"."wizard_id" = "wizard"."id") as "s" on true"#,
    ///     )
    /// );
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    pub fn inner_join_lateral(self, table: impl IntoTable, build: impl FnOnce(JoinBuilder) -> JoinBuilder) -> Self {
        self.push_join_with(JoinType::LateralInnerJoin, table, build)
    }

    /// Adds `left join lateral table on ..`, like [`inner_join_lateral`](Self::inner_join_lateral).
    ///
    /// Since v0.1.0.
    pub fn left_join_lateral(self, table: impl IntoTable, build: impl FnOnce(JoinBuilder) -> JoinBuilder) -> Self {
        self.push_join_with(JoinType::LateralLeftJoin, table, build)
    }

    /// Adds `cross join lateral table`, like [`inner_join_lateral`](Self::inner_join_lateral)
    /// without a condition.
    ///
    /// Since v0.1.0.
    pub fn cross_join_lateral(self, table: impl IntoTable) -> Self {
        self.push_join(parse_onless_join(JoinType::LateralCrossJoin, table))
    }

    /// Adds a condition `lhs op rhs` to the `having` clause, joined to the earlier ones with `and`.
    /// `rhs` is read as in [`and_where`](Self::and_where).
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
    /// # use kiseri_postgres::PostgresDialect;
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

    /// Combines the query with another by `union`, which drops duplicate rows. The operands are
    /// subqueries, as [`IntoSetOperands`] says: one, an array or `Vec` of them (one `union` each),
    /// or a closure over an [`ExpressionBuilder`] that returns either, as in
    /// `union(|eb: &ExpressionBuilder| eb.parens(eb.select_from(..)))` (the closure's parameter
    /// needs its type). A later `order_by`, `limit`, and `offset`
    /// apply to the combined result.
    ///
    /// ```
    /// # use kiseri::Kiseri;
    /// # use kiseri_postgres::PostgresDialect;
    /// # let db = Kiseri::new(PostgresDialect::compile_only());
    /// let query = db
    ///     .select_from("wizard")
    ///     .select("first_name as name")
    ///     .union(db.select_from("house").select("name"))
    ///     .order_by("name")
    ///     .limit(5)
    ///     .compile()?;
    /// assert_eq!(
    ///     query.sql,
    ///     r#"select "first_name" as "name" from "wizard" union select "name" from "house" order by "name" limit $1"#
    /// );
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    pub fn union(self, operands: impl IntoSetOperands) -> Self {
        self.push_set_operation(SetOperator::Union, false, operands)
    }

    /// Combines the query with another by `union all`, which keeps duplicate rows, like
    /// [`union`](Self::union).
    ///
    /// Since v0.1.0.
    pub fn union_all(self, operands: impl IntoSetOperands) -> Self {
        self.push_set_operation(SetOperator::Union, true, operands)
    }

    /// Combines the query with another by `intersect`, like [`union`](Self::union).
    ///
    /// Since v0.1.0.
    pub fn intersect(self, operands: impl IntoSetOperands) -> Self {
        self.push_set_operation(SetOperator::Intersect, false, operands)
    }

    /// Combines the query with another by `intersect all`, like [`union`](Self::union). SQLite has
    /// no `intersect all`, so `compile()` fails there with [`Error::UnsupportedClause`].
    ///
    /// Since v0.1.0.
    pub fn intersect_all(self, operands: impl IntoSetOperands) -> Self {
        self.push_set_operation(SetOperator::Intersect, true, operands)
    }

    /// Combines the query with another by `except`, like [`union`](Self::union).
    ///
    /// Since v0.1.0.
    pub fn except(self, operands: impl IntoSetOperands) -> Self {
        self.push_set_operation(SetOperator::Except, false, operands)
    }

    /// Combines the query with another by `except all`, like [`union`](Self::union). SQLite has no
    /// `except all`, so `compile()` fails there with [`Error::UnsupportedClause`].
    ///
    /// Since v0.1.0.
    pub fn except_all(self, operands: impl IntoSetOperands) -> Self {
        self.push_set_operation(SetOperator::Except, true, operands)
    }

    fn push_set_operation(mut self, operator: SetOperator, all: bool, operands: impl IntoSetOperands) -> Self {
        let eb = ExpressionBuilder::new(self.context.clone());
        if let Some(expressions) = keep(&mut self.error, operands.into_set_operands(&eb)) {
            self.node
                .set_operations
                .extend(expressions.into_iter().map(|expression| SetOperationNode {
                    operator,
                    expression,
                    all,
                }));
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

    /// Gives the query an alias, to use it as a column in `select_expr` or as a table in
    /// `select_from` and the join methods: `(select ...) as "alias"`.
    ///
    /// ```
    /// # use kiseri::Kiseri;
    /// # use kiseri_postgres::PostgresDialect;
    /// # let db = Kiseri::new(PostgresDialect::compile_only());
    /// let query = db
    ///     .select_from(db.select_from("spell").select(["wizard_id", "name"]).as_("s"))
    ///     .select_all()
    ///     .compile()?;
    /// assert_eq!(query.sql, r#"select * from (select "wizard_id", "name" from "spell") as "s""#);
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    pub fn as_(self, alias: &str) -> AliasedExpression {
        AliasedExpression::new(self.into_node(), alias)
    }

    /// The query as a subquery node, or the first input error.
    pub(crate) fn into_node(self) -> Result<ExpressionNode> {
        match self.error {
            Some(error) => Err(error),
            None => Ok(ExpressionNode::SelectQuery(Box::new(self.node))),
        }
    }
}

impl From<SelectQueryBuilder> for Expression {
    fn from(builder: SelectQueryBuilder) -> Self {
        Expression::from_result(builder.into_node())
    }
}

where_methods!(SelectQueryBuilder);
join_methods!(SelectQueryBuilder);

explain_methods!(SelectQueryBuilder, raw_end_modifiers);
execute_methods!(SelectQueryBuilder);
