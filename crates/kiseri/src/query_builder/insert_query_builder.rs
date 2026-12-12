//! Mirrors Kysely's `query-builder/insert-query-builder.ts`.

use super::QueryContext;
use crate::operation_node::{InsertQueryNode, RootNode};
use crate::parser::table_parser::parse_table;
use crate::query_id::QueryId;
use crate::{CompiledQuery, Error, Result};

/// Builds an `insert` query.
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct InsertQueryBuilder {
    context: QueryContext,
    node: InsertQueryNode,
    error: Option<Error>,
    query_id: QueryId,
}

impl InsertQueryBuilder {
    pub(crate) fn new(context: QueryContext, table: &str) -> Self {
        let (into, error) = match parse_table(table) {
            Ok(table) => (Some(table), None),
            Err(error) => (None, Some(error)),
        };
        Self {
            context,
            node: InsertQueryNode {
                into,
                columns: Vec::new(),
                values: None,
                returning: None,
                default_values: false,
            },
            error,
            query_id: QueryId::new(),
        }
    }

    /// Compiles the query to SQL text and parameters, or returns the first input error.
    ///
    /// Since v0.1.0.
    pub fn compile(&self) -> Result<CompiledQuery> {
        let root = RootNode::Insert(Box::new(self.node.clone()));
        self.context.compile(&self.error, root, self.query_id)
    }
}
