//! Mirrors Kysely's `query-builder/delete-query-builder.ts`.

use super::QueryContext;
use crate::operation_node::{DeleteQueryNode, FromNode, RootNode};
use crate::parser::table_parser::parse_aliased_table;
use crate::query_id::QueryId;
use crate::{CompiledQuery, Error, Result};

/// Builds a `delete` query.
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
