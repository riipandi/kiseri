//! Mirrors Kysely's `query-builder/delete-query-builder.ts`.

use super::{
    DeleteResult, QueryContext, execute_methods, explain_methods, join_methods, keep, returning_methods, where_methods,
};
use crate::IntoWriteTables;
use crate::operation_node::{DeleteQueryNode, FromNode, LimitNode, OrderByNode, RootNode, UsingNode, WithNode};
use crate::parser::order_by_parser::IntoOrderBy;
use crate::parser::table_parser::IntoTable;
use crate::parser::value_parser::parse_value;
use crate::query_id::QueryId;
use crate::{CompiledQuery, Error, Result};

/// Builds a `delete` query.
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri_postgres::PostgresDialect;
///
/// let db = Kiseri::new(PostgresDialect::compile_only());
/// let query = db
///     .delete_from("spell")
///     .and_where("name", "=", "Avada Kedavra")
///     .returning("id")
///     .compile()?;
/// assert_eq!(query.sql, r#"delete from "spell" where "name" = $1 returning "id""#);
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct DeleteQueryBuilder {
    context: QueryContext,
    node: DeleteQueryNode,
    error: Option<Error>,
    query_id: QueryId,
}

impl DeleteQueryBuilder {
    pub(crate) fn new(context: QueryContext, from: impl IntoWriteTables) -> Self {
        let (froms, error) = match from.into_aliased_tables() {
            Ok(tables) => (tables, None),
            Err(error) => (Vec::new(), Some(error)),
        };
        Self {
            context,
            node: DeleteQueryNode {
                with: None,
                from: FromNode { froms },
                using: None,
                joins: Vec::new(),
                where_: None,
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

    /// Adds a table to the `using` clause, whose columns the `where` can read:
    /// `delete from "wizard" using "house"`. A call after the first adds another table. A join
    /// with no `using` makes `compile()` return [`Error::InvalidJoin`], whichever order the calls
    /// came in. SQLite has no `using`, so `compile()` fails there with [`Error::UnsupportedClause`].
    ///
    /// ```
    /// use kiseri::Kiseri;
    /// use kiseri_postgres::PostgresDialect;
    ///
    /// let db = Kiseri::new(PostgresDialect::compile_only());
    /// let query = db
    ///     .delete_from("wizard")
    ///     .using("house")
    ///     .and_where_ref("house.id", "=", "wizard.house_id")
    ///     .and_where("house.name", "=", "Slytherin")
    ///     .compile()?;
    /// assert_eq!(
    ///     query.sql,
    ///     r#"delete from "wizard" using "house" where "house"."id" = "wizard"."house_id" and "house"."name" = $1"#
    /// );
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    pub fn using(mut self, table: impl IntoTable) -> Self {
        if let Some(table) = keep(&mut self.error, table.into_table()) {
            self.node
                .using
                .get_or_insert_with(|| UsingNode { tables: Vec::new() })
                .tables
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
    ///     .delete_from("wizard")
    ///     .order_by("last_name")
    ///     .limit(5)
    ///     .compile()
    ///     .unwrap_err();
    /// assert!(matches!(error, Error::UnsupportedClause { clause, .. } if clause == Clause::DeleteOrderByLimit.name()));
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
        let root = RootNode::Delete(Box::new(self.node.clone()));
        self.context.compile(&self.error, root, self.query_id)
    }
}

where_methods!(DeleteQueryBuilder);
join_methods!(DeleteQueryBuilder);
returning_methods!(DeleteQueryBuilder);
explain_methods!(DeleteQueryBuilder, end_modifiers);

impl DeleteQueryBuilder {
    /// Runs the query and returns the number of rows deleted (0 when the driver cannot say).
    /// Rows from a `returning` clause are dropped; use `execute` for them.
    ///
    /// Since v0.1.0.
    pub async fn execute_result(&self) -> Result<DeleteResult> {
        let result = self.run().await?;
        Ok(DeleteResult {
            num_deleted_rows: result.num_affected_rows.unwrap_or(0),
        })
    }
}

execute_methods!(DeleteQueryBuilder);
