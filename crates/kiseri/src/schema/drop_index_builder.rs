//! Mirrors Kysely's `schema/drop-index-builder.ts`.

use super::compile_methods;
use crate::Error;
use crate::operation_node::{DropIndexNode, RootNode, SchemableIdentifierNode};
use crate::parser::identifier;
use crate::parser::table_parser::parse_table;
use crate::query_builder::{QueryContext, keep};
use crate::query_id::QueryId;

/// Builds a `drop index` statement.
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct DropIndexBuilder {
    context: QueryContext,
    node: DropIndexNode,
    error: Option<Error>,
    query_id: QueryId,
}

impl DropIndexBuilder {
    pub(crate) fn new(context: QueryContext, index_name: &str) -> Self {
        Self {
            context,
            node: DropIndexNode {
                name: SchemableIdentifierNode {
                    schema: None,
                    identifier: identifier(index_name),
                },
                table: None,
                if_exists: false,
                cascade: false,
            },
            error: None,
            query_id: QueryId::new(),
        }
    }

    /// Adds `on table`, which MySQL and MSSQL require.
    ///
    /// Since v0.1.0.
    pub fn on(mut self, table: &str) -> Self {
        if let Some(table) = keep(&mut self.error, parse_table(table)) {
            self.node.table = Some(table);
        }
        self
    }

    /// Adds `if exists`.
    ///
    /// Since v0.1.0.
    pub fn if_exists(mut self) -> Self {
        self.node.if_exists = true;
        self
    }

    /// Adds `cascade`.
    ///
    /// Since v0.1.0.
    pub fn cascade(mut self) -> Self {
        self.node.cascade = true;
        self
    }

    fn root(&self) -> RootNode {
        RootNode::DropIndex(Box::new(self.node.clone()))
    }
}

compile_methods!(DropIndexBuilder);
