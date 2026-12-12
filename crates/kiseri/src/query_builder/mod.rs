//! The query builders, as in Kysely's `query-builder/` folder.
//!
//! Every method takes the builder by value and returns it. A builder parses its input as it is
//! given and keeps the first error until `compile()` returns it.

mod delete_query_builder;
mod insert_query_builder;
mod select_query_builder;
mod update_query_builder;

use std::sync::Arc;

pub use delete_query_builder::DeleteQueryBuilder;
pub use insert_query_builder::InsertQueryBuilder;
pub use select_query_builder::SelectQueryBuilder;
pub use update_query_builder::UpdateQueryBuilder;

use crate::dialect::DialectAdapter;
use crate::operation_node::{RootNode, SelectionNode};
use crate::parser::reference_parser::IntoNames;
use crate::parser::select_parser::parse_select_expression;
use crate::query_compiler::{CompiledQuery, QueryCompiler};
use crate::query_id::QueryId;
use crate::{Error, Result};

/// What a [`Kiseri`](crate::Kiseri) instance hands to each builder it starts: the shared compiler
/// and adapter, as Kysely's builders reach them through their executor.
#[derive(Clone)]
pub(crate) struct QueryContext {
    pub(crate) compiler: Arc<dyn QueryCompiler>,
    // Only running a query reads it, to tell whether rows come back from `returning`.
    #[allow(dead_code)]
    pub(crate) adapter: Arc<dyn DialectAdapter>,
}

impl QueryContext {
    /// Returns the stored input error, or compiles `root`.
    pub(crate) fn compile(&self, error: &Option<Error>, root: RootNode, query_id: QueryId) -> Result<CompiledQuery> {
        match error {
            Some(error) => Err(error.clone()),
            None => self.compiler.compile_query(&root, query_id),
        }
    }
}

/// Stores the first error of a builder and hands back the value of an `Ok`.
pub(crate) fn keep<T>(error: &mut Option<Error>, result: Result<T>) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(e) => {
            error.get_or_insert(e);
            None
        }
    }
}

pub(crate) fn parse_selections(names: impl IntoNames) -> Result<Vec<SelectionNode>> {
    names
        .into_names()
        .iter()
        .map(|name| parse_select_expression(name))
        .collect()
}

/// Adds `where_`, `where_ref`, and `where_expr` to a builder with `node.where_`, `context`, and
/// `error` fields.
macro_rules! where_methods {
    ($builder:ident) => {
        impl $builder {
            /// Adds a condition `lhs op rhs` to the `where` clause, joined to the earlier ones with
            /// `and`.
            ///
            /// `rhs` is a value, a list of values, an optional value, an
            /// [`Expression`](crate::Expression), or a subquery, and it is bound as a parameter. `op` is an
            /// [`Op`](crate::Op) or its SQL spelling.
            /// An empty list with `in` compiles to `1 = 0`, and `= None` to `is null`.
            ///
            /// Since v0.1.0.
            pub fn where_(
                self,
                lhs: impl $crate::IntoReference,
                op: impl TryInto<$crate::Op, Error: Into<$crate::Error>>,
                rhs: impl $crate::IntoOperand,
            ) -> Self {
                let condition = $crate::parser::binary_operation_parser::parse_value_comparison(lhs, op, rhs);
                self.and_where(condition)
            }

            /// Adds a condition `lhs op rhs` where `rhs` is a column, as in
            /// `where_ref("h.id", "=", "w.house_id")`.
            ///
            /// Since v0.1.0.
            pub fn where_ref(
                self,
                lhs: impl $crate::IntoReference,
                op: impl TryInto<$crate::Op, Error: Into<$crate::Error>>,
                rhs: impl $crate::IntoReference,
            ) -> Self {
                let condition = $crate::parser::binary_operation_parser::parse_referential_comparison(lhs, op, rhs);
                self.and_where(condition)
            }

            /// Adds the condition the closure builds.
            ///
            /// Since v0.1.0.
            pub fn where_expr(self, build: impl FnOnce(&$crate::ExpressionBuilder) -> $crate::Expression) -> Self {
                let condition = build(&$crate::ExpressionBuilder::new(self.context.clone())).into_node();
                self.and_where(condition)
            }

            fn and_where(mut self, condition: $crate::Result<$crate::operation_node::ExpressionNode>) -> Self {
                if let Some(condition) = $crate::query_builder::keep(&mut self.error, condition) {
                    let existing = self.node.where_.take().map(|n| n.where_);
                    self.node.where_ = Some($crate::operation_node::WhereNode {
                        where_: $crate::parser::binary_operation_parser::and_condition(existing, condition),
                    });
                }
                self
            }
        }
    };
}

/// Adds `returning` and `returning_all` to a builder with `node.returning` and `error` fields.
macro_rules! returning_methods {
    ($builder:ident) => {
        impl $builder {
            /// Adds columns to the `returning` clause: one name or a list, each `column`,
            /// `table.column`, or either followed by ` as alias`.
            ///
            /// Since v0.1.0.
            pub fn returning(mut self, selections: impl $crate::IntoNames) -> Self {
                if let Some(selections) =
                    $crate::query_builder::keep(&mut self.error, $crate::query_builder::parse_selections(selections))
                {
                    self.add_returning(selections);
                }
                self
            }

            /// Adds `*` to the `returning` clause.
            ///
            /// Since v0.1.0.
            pub fn returning_all(mut self) -> Self {
                self.add_returning(vec![$crate::parser::select_parser::parse_select_all()]);
                self
            }

            fn add_returning(&mut self, selections: Vec<$crate::operation_node::SelectionNode>) {
                match &mut self.node.returning {
                    Some(returning) => returning.selections.extend(selections),
                    None => self.node.returning = Some($crate::operation_node::ReturningNode { selections }),
                }
            }
        }
    };
}

pub(crate) use returning_methods;
pub(crate) use where_methods;

#[cfg(test)]
mod tests;
