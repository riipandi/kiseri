//! Mirrors Kysely's `query-builder/delete-query-builder.ts`.

use super::{QueryContext, returning_methods, where_methods};
use crate::operation_node::{DeleteQueryNode, FromNode, RootNode};
use crate::parser::table_parser::parse_aliased_table;
use crate::query_id::QueryId;
use crate::{CompiledQuery, Error, Result};

/// Builds a `delete` query.
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri::dialect::postgres::PostgresDialect;
///
/// let db = Kiseri::new(PostgresDialect::compile_only());
/// let query = db
///     .delete_from("spell")
///     .where_("name", "=", "Avada Kedavra")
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
    pub(crate) fn new(context: QueryContext, from: &str) -> Self {
        let (froms, error) = match parse_aliased_table(from) {
            Ok(table) => (vec![table], None),
            Err(error) => (Vec::new(), Some(error)),
        };
        Self {
            context,
            node: DeleteQueryNode {
                from: FromNode { froms },
                where_: None,
                returning: None,
            },
            error,
            query_id: QueryId::new(),
        }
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
returning_methods!(DeleteQueryBuilder);
