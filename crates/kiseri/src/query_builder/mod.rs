//! The query builders, as in Kysely's `query-builder/` folder.
//!
//! Every method takes the builder by value and returns it. A builder parses its input as it is
//! given and keeps the first error until `compile()` returns it.

mod delete_query_builder;
mod insert_query_builder;
mod results;
mod select_query_builder;
mod update_query_builder;

use std::sync::Arc;

pub use delete_query_builder::DeleteQueryBuilder;
pub use insert_query_builder::InsertQueryBuilder;
pub use results::{DeleteResult, InsertResult, UpdateResult};
pub use select_query_builder::SelectQueryBuilder;
pub use update_query_builder::UpdateQueryBuilder;

use crate::dialect::DialectAdapter;
use crate::driver::{CancelStrategy, Driver};
use crate::executor::Pinned;
use crate::introspection::DatabaseIntrospector;
use crate::operation_node::{RootNode, SelectionNode};
use crate::parser::reference_parser::IntoNames;
use crate::parser::select_parser::parse_select_expression;
use crate::query_compiler::{CompiledQuery, QueryCompiler};
use crate::query_id::QueryId;
use crate::{Error, Result};

/// What a [`Kiseri`](crate::Kiseri) instance hands to each builder it starts: the shared compiler,
/// adapter, and driver, as Kysely's builders reach them through their executor.
#[derive(Clone)]
pub(crate) struct QueryContext {
    pub(crate) compiler: Arc<dyn QueryCompiler>,
    // Nothing reads it yet; plugins and the migrator will ask what the database supports.
    #[allow(dead_code)]
    pub(crate) adapter: Arc<dyn DialectAdapter>,
    pub(crate) driver: Arc<dyn Driver>,
    pub(crate) introspector: Arc<dyn DatabaseIntrospector>,
    pub(crate) cancel_strategy: CancelStrategy,
    /// The connection a transaction or a `connection` block holds; builders of the outer `Kiseri`
    /// have none and take one from the driver per query.
    pub(crate) pinned: Option<Arc<Pinned>>,
    #[cfg(feature = "tracing")]
    pub(crate) log_parameters: bool,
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

/// Adds the execute methods to a builder with a `context` field and a `compile` method.
macro_rules! execute_methods {
    ($builder:ident) => {
        impl $builder {
            async fn run(&self) -> $crate::Result<$crate::driver::QueryResult> {
                let query = self.compile()?;
                self.context.execute(&query).await
            }

            /// Compiles and runs the query, and returns its rows: those of a `select`, or of a
            /// write with `returning`. A write without `returning` returns none; use
            /// `execute_result` for its summary.
            ///
            /// Returns [`Error::NoDriver`](crate::Error::NoDriver) when the dialect is
            /// `compile_only()`.
            ///
            /// Since v0.1.0.
            pub async fn execute(&self) -> $crate::Result<Vec<$crate::Row>> {
                Ok(self.run().await?.rows)
            }

            /// Runs the query and returns the first row, or `None` when it returns no row.
            ///
            /// Since v0.1.0.
            pub async fn execute_take_first(&self) -> $crate::Result<Option<$crate::Row>> {
                Ok(self.run().await?.rows.into_iter().next())
            }

            /// Runs the query and returns the first row, or [`Error::NoResult`](crate::Error::NoResult)
            /// when it returns none.
            ///
            /// Since v0.1.0.
            pub async fn execute_take_first_or_throw(&self) -> $crate::Result<$crate::Row> {
                self.execute_take_first().await?.ok_or($crate::Error::NoResult)
            }

            /// Runs the query and decodes each row as `T`.
            ///
            /// Since v0.1.0.
            pub async fn execute_as<T: $crate::FromRow>(&self) -> $crate::Result<Vec<T>> {
                self.run().await?.rows.iter().map(T::from_row).collect()
            }

            /// Runs the query and decodes the first row as `T`, or returns `None` when it returns
            /// no row.
            ///
            /// Since v0.1.0.
            pub async fn execute_take_first_as<T: $crate::FromRow>(&self) -> $crate::Result<Option<T>> {
                self.execute_take_first()
                    .await?
                    .as_ref()
                    .map(T::from_row)
                    .transpose()
            }

            /// Runs the query and decodes the first row as `T`, or returns
            /// [`Error::NoResult`](crate::Error::NoResult) when it returns no row.
            ///
            /// Since v0.1.0.
            pub async fn execute_take_first_or_throw_as<T: $crate::FromRow>(&self) -> $crate::Result<T> {
                T::from_row(&self.execute_take_first_or_throw().await?)
            }

            /// Sets what happens to this query when its future or stream is dropped before it
            /// finishes, instead of the dialect's default.
            ///
            /// Since v0.1.0.
            pub fn cancel_strategy(mut self, strategy: $crate::driver::CancelStrategy) -> Self {
                self.context.cancel_strategy = strategy;
                self
            }

            /// Runs the query and yields its rows one at a time. The driver reads `chunk_size`
            /// rows per round trip (Kysely's default is 100), and the stream holds its connection
            /// until it ends or is dropped; dropping it early cancels the query as
            /// [`cancel_strategy`](Self::cancel_strategy) says.
            ///
            /// The stream does not borrow the builder. Inside a transaction, other queries of the
            /// transaction wait until the stream ends or is dropped, so finish or drop it before
            /// awaiting them. An error ends the stream after it is yielded; a query that does not
            /// compile yields its error as the only item.
            ///
            /// Since v0.1.0.
            pub fn stream(
                &self,
                chunk_size: usize,
            ) -> impl futures_core::Stream<Item = $crate::Result<$crate::Row>> + use<> {
                $crate::executor::RowStream::new(self.context.stream(self.compile(), chunk_size), Ok)
            }

            /// Like [`stream`](Self::stream), decoding each row as `T`.
            ///
            /// Since v0.1.0.
            pub fn stream_as<T: $crate::FromRow>(
                &self,
                chunk_size: usize,
            ) -> impl futures_core::Stream<Item = $crate::Result<T>> + use<T> {
                $crate::executor::RowStream::new(self.context.stream(self.compile(), chunk_size), |row| {
                    T::from_row(&row)
                })
            }
        }
    };
}

pub(crate) use execute_methods;
pub(crate) use returning_methods;
pub(crate) use where_methods;

#[cfg(test)]
mod tests;
