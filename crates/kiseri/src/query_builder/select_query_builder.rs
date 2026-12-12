//! Mirrors Kysely's `query-builder/select-query-builder.ts`.

use super::QueryContext;
use crate::operation_node::{FromNode, RootNode, SelectAllNode, SelectQueryNode, SelectionNode, SelectionNodeChild};
use crate::parser::table_parser::parse_aliased_table;
use crate::query_id::QueryId;
use crate::{CompiledQuery, Error, Result};

/// Builds a `select` query.
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct SelectQueryBuilder {
    context: QueryContext,
    node: SelectQueryNode,
    error: Option<Error>,
    query_id: QueryId,
}

impl SelectQueryBuilder {
    pub(crate) fn new(context: QueryContext, from: &str) -> Self {
        let (froms, error) = match parse_aliased_table(from) {
            Ok(table) => (vec![table], None),
            Err(error) => (Vec::new(), Some(error)),
        };
        Self {
            context,
            node: SelectQueryNode {
                from: Some(FromNode { froms }),
                selections: Vec::new(),
                joins: Vec::new(),
                group_by: None,
                order_by: None,
                where_: None,
                limit: None,
                offset: None,
                having: None,
            },
            error,
            query_id: QueryId::new(),
        }
    }

    /// Selects every column: `select *`.
    ///
    /// Since v0.1.0.
    pub fn select_all(mut self) -> Self {
        self.node.selections.push(SelectionNode {
            selection: SelectionNodeChild::SelectAll(SelectAllNode),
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
}
