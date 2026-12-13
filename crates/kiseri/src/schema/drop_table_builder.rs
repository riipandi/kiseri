//! Mirrors Kysely's `schema/drop-table-builder.ts`.

use super::{compile_methods, placeholder_table};
use crate::Error;
use crate::operation_node::{DropTableNode, RootNode};
use crate::parser::table_parser::parse_table;
use crate::query_builder::{QueryContext, keep};
use crate::query_id::QueryId;

/// Builds a `drop table` statement.
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct DropTableBuilder {
    context: QueryContext,
    node: DropTableNode,
    error: Option<Error>,
    query_id: QueryId,
}

impl DropTableBuilder {
    pub(crate) fn new(context: QueryContext, table: &str) -> Self {
        let mut error = None;
        let table = keep(&mut error, parse_table(table)).unwrap_or_else(placeholder_table);
        Self {
            context,
            node: DropTableNode {
                table,
                temporary: false,
                if_exists: false,
                cascade: false,
            },
            error,
            query_id: QueryId::new(),
        }
    }

    /// Adds `temporary`.
    ///
    /// Since v0.1.0.
    pub fn temporary(mut self) -> Self {
        self.node.temporary = true;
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
        RootNode::DropTable(Box::new(self.node.clone()))
    }
}

compile_methods!(DropTableBuilder);
