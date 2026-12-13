//! Mirrors Kysely's `query-builder/update-query-builder.ts`.

use super::{QueryContext, UpdateResult, execute_methods, keep, returning_methods, where_methods};
use crate::operation_node::{RootNode, UpdateQueryNode};
use crate::parser::reference_parser::IntoReference;
use crate::parser::table_parser::parse_aliased_table;
use crate::parser::update_set_parser::parse_update;
use crate::parser::value_parser::IntoOperand;
use crate::query_id::QueryId;
use crate::{CompiledQuery, Error, Expression, ExpressionBuilder, Result};

/// Builds an `update` query.
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri::dialect::postgres::PostgresDialect;
///
/// let db = Kiseri::new(PostgresDialect::compile_only());
/// let query = db
///     .update_table("wizard")
///     .set("house_id", 3)
///     .where_("first_name", "=", "Luna")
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
    pub(crate) fn new(context: QueryContext, table: &str) -> Self {
        let (table, error) = match parse_aliased_table(table) {
            Ok(table) => (Some(table), None),
            Err(error) => (None, Some(error)),
        };
        Self {
            context,
            node: UpdateQueryNode {
                table,
                where_: None,
                updates: Vec::new(),
                returning: None,
            },
            error,
            query_id: QueryId::new(),
        }
    }

    /// Adds the assignment `column = value`. `value` is a value, an optional value, an
    /// [`Expression`](crate::Expression), or a subquery.
    ///
    /// Since v0.1.0.
    pub fn set(mut self, column: impl IntoReference, value: impl IntoOperand) -> Self {
        if let Some(update) = keep(&mut self.error, parse_update(column, value)) {
            self.node.updates.push(update);
        }
        self
    }

    /// Adds the assignment `column = <expression>`, with the expression built by the closure, as
    /// in `set_expr("first_name", |eb| eb.ref_("last_name"))`.
    ///
    /// Since v0.1.0.
    pub fn set_expr(self, column: impl IntoReference, build: impl FnOnce(&ExpressionBuilder) -> Expression) -> Self {
        let value = build(&ExpressionBuilder::new(self.context.clone()));
        self.set(column, value)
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
returning_methods!(UpdateQueryBuilder);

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
