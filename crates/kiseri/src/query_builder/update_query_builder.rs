//! Mirrors Kysely's `query-builder/update-query-builder.ts`.

use super::{
    QueryContext, UpdateResult, execute_methods, explain_methods, join_methods, keep, returning_methods, where_methods,
};
use crate::IntoWriteTables;
use crate::operation_node::{FromNode, LimitNode, OrderByNode, RootNode, UpdateQueryNode, WithNode};
use crate::parser::order_by_parser::IntoOrderBy;
use crate::parser::reference_parser::IntoReference;
use crate::parser::table_parser::IntoTable;
use crate::parser::update_set_parser::{IntoAssignments, parse_expression_update, parse_named_update, parse_update};
use crate::parser::value_parser::parse_value;
use crate::query_id::QueryId;
use crate::table::OperandFor;
use crate::{CompiledQuery, Error, Expression, ExpressionBuilder, Result};

/// Builds an `update` query.
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri_postgres::PostgresDialect;
///
/// let db = Kiseri::new(PostgresDialect::compile_only());
/// let query = db
///     .update_table("wizard")
///     .set("house_id", 3)
///     .and_where("first_name", "=", "Luna")
///     .compile()?;
/// assert_eq!(query.sql, r#"update "wizard" set "house_id" = $1 where "first_name" = $2"#);
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct UpdateQueryBuilder {
    context: QueryContext,
    node: UpdateQueryNode,
    error: Option<Error>,
    query_id: QueryId,
}

impl UpdateQueryBuilder {
    pub(crate) fn new(context: QueryContext, table: impl IntoWriteTables) -> Self {
        let (tables, error) = match table.into_aliased_tables() {
            Ok(tables) => (tables, None),
            Err(error) => (Vec::new(), Some(error)),
        };
        Self {
            context,
            node: UpdateQueryNode {
                with: None,
                tables,
                from: None,
                joins: Vec::new(),
                where_: None,
                updates: Vec::new(),
                returning: None,
                order_by: None,
                limit: None,
                end_modifiers: Vec::new(),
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

    /// Adds the assignment `column = value`. `value` is a value, an optional value, an
    /// [`Expression`](crate::Expression), or a subquery. For a typed
    /// [`Column`](crate::table::Column) it must fit the column's value type, as the right side of
    /// [`and_where`](Self::and_where) must.
    ///
    /// Since v0.1.0.
    pub fn set<C: IntoReference>(mut self, column: C, value: impl OperandFor<C::Operand>) -> Self {
        if let Some(update) = keep(&mut self.error, parse_update(column, value)) {
            self.node.updates.push(update);
        }
        self
    }

    /// Adds one assignment for each column the patch sets, as `set` does: the `<Name>Patch` struct
    /// of `#[derive(Table)]` sets the columns whose field is `Some`. A patch with no `Some` field
    /// adds nothing, so an update with no other `set` fails with
    /// [`Error::EmptyUpdate`](crate::Error::EmptyUpdate) at `compile()`.
    ///
    /// Since v0.1.0.
    pub fn set_from(mut self, patch: impl IntoAssignments) -> Self {
        for (column, value) in patch.into_assignments() {
            self.node.updates.push(parse_named_update(&column, value));
        }
        self
    }

    /// Adds the assignment `column = <expression>`, with the expression built by the closure, as
    /// in `set_expr("first_name", |eb| eb.ref_("last_name"))`.
    ///
    /// Since v0.1.0.
    pub fn set_expr(
        mut self,
        column: impl IntoReference,
        build: impl FnOnce(&ExpressionBuilder) -> Expression,
    ) -> Self {
        let value = build(&ExpressionBuilder::new(self.context.clone()));
        if let Some(update) = keep(&mut self.error, parse_expression_update(column, value)) {
            self.node.updates.push(update);
        }
        self
    }

    /// Adds a table to the `from` clause, which follows `set`, so the assignments and the `where`
    /// can read its columns: `update "wizard" set .. from "house"`. A call after the first adds
    /// another table. A join with no `from` makes `compile()` return [`Error::InvalidJoin`],
    /// whichever order the calls came in.
    ///
    /// ```
    /// use kiseri::Kiseri;
    /// use kiseri_postgres::PostgresDialect;
    ///
    /// let db = Kiseri::new(PostgresDialect::compile_only());
    /// let query = db
    ///     .update_table("wizard")
    ///     .from("house")
    ///     .set_expr("last_name", |eb| eb.ref_("house.founder"))
    ///     .and_where_ref("house.id", "=", "wizard.house_id")
    ///     .compile()?;
    /// assert_eq!(
    ///     query.sql,
    ///     r#"update "wizard" set "last_name" = "house"."founder" from "house" where "house"."id" = "wizard"."house_id""#
    /// );
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    pub fn from(mut self, table: impl IntoTable) -> Self {
        if let Some(table) = keep(&mut self.error, table.into_table()) {
            self.node
                .from
                .get_or_insert_with(|| FromNode { froms: Vec::new() })
                .froms
                .push(table);
        }
        self
    }

    /// Adds a column to the `order by` clause that ends the statement, as
    /// [`SelectQueryBuilder::order_by`](super::SelectQueryBuilder::order_by) reads it. MySQL and
    /// MariaDB take it; Postgres and SQLite do not, so `compile()` fails there with
    /// [`Error::UnsupportedClause`].
    ///
    /// ```
    /// use kiseri::{Clause, Error, Kiseri};
    /// use kiseri_postgres::PostgresDialect;
    ///
    /// let db = Kiseri::new(PostgresDialect::compile_only());
    /// let error = db
    ///     .update_table("wizard")
    ///     .set("year", 2)
    ///     .order_by("last_name")
    ///     .limit(2)
    ///     .compile()
    ///     .unwrap_err();
    /// assert!(matches!(error, Error::UnsupportedClause { clause, .. } if clause == Clause::UpdateOrderByLimit.name()));
    /// ```
    ///
    /// Since v0.3.0.
    pub fn order_by(mut self, sort: impl IntoOrderBy) -> Self {
        if let Some(item) = keep(&mut self.error, sort.into_order_by()) {
            match &mut self.node.order_by {
                Some(order_by) => order_by.items.push(item),
                None => self.node.order_by = Some(OrderByNode { items: vec![item] }),
            }
        }
        self
    }

    /// Sets the row limit, bound as a parameter. See [`order_by`](Self::order_by) for where it
    /// runs.
    ///
    /// Since v0.3.0.
    pub fn limit(mut self, limit: impl Into<i64>) -> Self {
        self.node.limit = Some(LimitNode {
            limit: parse_value(limit.into()),
        });
        self
    }

    /// Compiles the query to SQL text and parameters, or returns the first input error.
    ///
    /// Since v0.1.0.
    pub fn compile(&self) -> Result<CompiledQuery> {
        let root = RootNode::Update(Box::new(self.node.clone()));
        self.context.compile(&self.error, root, self.query_id)
    }
}

where_methods!(UpdateQueryBuilder);
join_methods!(UpdateQueryBuilder);
returning_methods!(UpdateQueryBuilder);
explain_methods!(UpdateQueryBuilder, end_modifiers);

impl UpdateQueryBuilder {
    /// Runs the query and returns the number of rows updated (0 when the driver cannot say).
    /// Rows from a `returning` clause are dropped; use `execute` for them.
    ///
    /// Since v0.1.0.
    pub async fn execute_result(&self) -> Result<UpdateResult> {
        let result = self.run().await?;
        Ok(UpdateResult {
            num_updated_rows: result.num_affected_rows.unwrap_or(0),
        })
    }
}

execute_methods!(UpdateQueryBuilder);
