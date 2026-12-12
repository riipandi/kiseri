//! Mirrors Kysely's `query-builder/update-query-builder.ts`.

use super::QueryContext;
use crate::operation_node::{RootNode, UpdateQueryNode};
use crate::parser::table_parser::parse_aliased_table;
use crate::query_id::QueryId;
use crate::{CompiledQuery, Error, Result};

/// Builds an `update` query.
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

    /// Compiles the query to SQL text and parameters, or returns the first input error.
    ///
    /// Since v0.1.0.
    pub fn compile(&self) -> Result<CompiledQuery> {
        let root = RootNode::Update(Box::new(self.node.clone()));
        self.context.compile(&self.error, root, self.query_id)
    }
}
