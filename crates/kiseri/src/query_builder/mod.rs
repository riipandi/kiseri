//! The query builders, as in Kysely's `query-builder/` folder.
//!
//! Every method takes the builder by value and returns it. A builder parses its input as it is
//! given and keeps the first error until `compile()` returns it.

mod aggregate_function_builder;
mod case_builder;
mod delete_query_builder;
mod function_module;
mod insert_query_builder;
mod join_builder;
mod json_path_builder;
mod merge_query_builder;
mod on_conflict_builder;
mod over_builder;
mod results;
mod select_query_builder;
mod update_query_builder;

use std::sync::Arc;

pub use aggregate_function_builder::AggregateFunctionBuilder;
pub use case_builder::{CaseBuilder, CaseEndBuilder, CaseThenBuilder, CaseWhenBuilder, SearchedCase, SimpleCase};
pub use delete_query_builder::DeleteQueryBuilder;
pub use function_module::FunctionModule;
pub use insert_query_builder::InsertQueryBuilder;
pub use join_builder::JoinBuilder;
pub use json_path_builder::{JsonOp, JsonPathBuilder};
pub use merge_query_builder::{
    MatchedThenableMergeQueryBuilder, MergeQueryBuilder, MergeSetBuilder, NotMatchedThenableMergeQueryBuilder,
    WheneableMergeQueryBuilder,
};
pub use on_conflict_builder::OnConflictBuilder;
pub use over_builder::OverBuilder;
pub use results::{DeleteResult, InsertResult, MergeResult, UpdateResult};
pub use select_query_builder::SelectQueryBuilder;
pub use update_query_builder::UpdateQueryBuilder;

use crate::dialect::DialectAdapter;
use crate::driver::{CancelStrategy, Driver};
use crate::executor::Pinned;
use crate::introspection::DatabaseIntrospector;
use crate::operation_node::{RootNode, SelectionNode};
use crate::parser::reference_parser::IntoNames;
use crate::parser::select_parser::parse_select_expression;
use crate::plugin::Plugins;
use crate::query_compiler::{CompiledQuery, QueryCompiler};
use crate::query_id::QueryId;
use crate::{Error, Result};

/// What a [`Kiseri`](crate::Kiseri) instance hands to each builder it starts: the shared compiler,
/// adapter, and driver, as Kysely's builders reach them through their executor.
#[derive(Clone)]
pub(crate) struct QueryContext {
    pub(crate) compiler: Arc<dyn QueryCompiler>,
    pub(crate) adapter: Arc<dyn DialectAdapter>,
    pub(crate) driver: Arc<dyn Driver>,
    pub(crate) introspector: Arc<dyn DatabaseIntrospector>,
    pub(crate) cancel_strategy: CancelStrategy,
    /// The plugins of the instance, in registration order.
    pub(crate) plugins: Plugins,
    /// The connection a transaction or a `connection` block holds; builders of the outer `Kiseri`
    /// have none and take one from the driver per query.
    pub(crate) pinned: Option<Arc<Pinned>>,
    #[cfg(feature = "tracing")]
    pub(crate) log_parameters: bool,
}

impl QueryContext {
    /// Returns the stored input error, or compiles `root` after the plugins have rewritten it.
    pub(crate) fn compile(&self, error: &Option<Error>, root: RootNode, query_id: QueryId) -> Result<CompiledQuery> {
        match error {
            Some(error) => Err(error.clone()),
            None => self
                .compiler
                .compile_query(&self.transform_query(root, query_id), query_id),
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

/// Adds `and_where`, `and_where_ref`, and `and_where_expr` to a builder with `node.where_`, `context`, and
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
            /// When `lhs` is a typed [`Column`](crate::table::Column), `rhs` must fit its value type
            /// (see [`OperandFor`](crate::table::OperandFor)); a string, an expression, or a subquery on
            /// the left takes any operand.
            ///
            /// Since v0.1.0.
            pub fn and_where<L: $crate::IntoReference>(
                self,
                lhs: L,
                op: impl TryInto<$crate::Op, Error: Into<$crate::Error>>,
                rhs: impl $crate::table::OperandFor<L::Operand>,
            ) -> Self {
                let condition = $crate::parser::binary_operation_parser::parse_typed_value_comparison(lhs, op, rhs);
                self.push_where(condition)
            }

            /// Adds a condition `lhs op rhs` where `rhs` is a column, as in
            /// `and_where_ref("h.id", "=", "w.house_id")`. Two typed [`Column`](crate::table::Column)
            /// handles must hold one value type (an `Option<V>` handle meets a `V` handle); a handle and a string,
            /// or an expression, mix freely. See [`ComparableWith`](crate::table::ComparableWith).
            ///
            /// Since v0.1.0.
            pub fn and_where_ref<L: $crate::IntoReference, R: $crate::IntoReference>(
                self,
                lhs: L,
                op: impl TryInto<$crate::Op, Error: Into<$crate::Error>>,
                rhs: R,
            ) -> Self
            where
                R::Operand: $crate::table::ComparableWith<L::Operand>,
            {
                let condition =
                    $crate::parser::binary_operation_parser::parse_typed_referential_comparison(lhs, op, rhs);
                self.push_where(condition)
            }

            /// Adds the condition the closure builds.
            ///
            /// Since v0.1.0.
            pub fn and_where_expr(self, build: impl FnOnce(&$crate::ExpressionBuilder) -> $crate::Expression) -> Self {
                let condition = build(&$crate::ExpressionBuilder::new(self.context.clone())).into_node();
                self.push_where(condition)
            }

            fn push_where(mut self, condition: $crate::Result<$crate::operation_node::ExpressionNode>) -> Self {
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

/// Adds the `inner`, `left`, `right`, and `full` joins, each as `x_join(table, lhs, rhs)` and as
/// `x_join_on(table, |join| ..)`, to a builder with `node.joins`, `context`, and `error` fields.
macro_rules! join_methods {
    ($builder:ident) => {
        impl $builder {
            /// Adds `inner join table on lhs = rhs`. `table` may carry an alias (`"house as h"`), or
            /// be a subquery or raw SQL with its alias (`eb.select_from(..).as_("h")`); `lhs` and
            /// `rhs` are column references: strings, or typed [`Column`](crate::table::Column)
            /// handles of one value type (an `Option<V>` handle meets a `V` handle), mixed freely with strings. For more than one condition, use
            /// [`inner_join_on`](Self::inner_join_on).
            ///
            /// Since v0.1.0.
            pub fn inner_join<L: $crate::IntoReference, R: $crate::IntoReference>(
                self,
                table: impl $crate::IntoTable,
                lhs: L,
                rhs: R,
            ) -> Self
            where
                R::Operand: $crate::table::ComparableWith<L::Operand>,
            {
                self.push_join($crate::parser::join_parser::parse_single_on_join(
                    $crate::operation_node::JoinType::InnerJoin,
                    table,
                    lhs,
                    rhs,
                ))
            }

            /// Adds `left join table on lhs = rhs`, like [`inner_join`](Self::inner_join).
            ///
            /// Since v0.1.0.
            pub fn left_join<L: $crate::IntoReference, R: $crate::IntoReference>(
                self,
                table: impl $crate::IntoTable,
                lhs: L,
                rhs: R,
            ) -> Self
            where
                R::Operand: $crate::table::ComparableWith<L::Operand>,
            {
                self.push_join($crate::parser::join_parser::parse_single_on_join(
                    $crate::operation_node::JoinType::LeftJoin,
                    table,
                    lhs,
                    rhs,
                ))
            }

            /// Adds `right join table on lhs = rhs`, like [`inner_join`](Self::inner_join).
            ///
            /// Since v0.1.0.
            pub fn right_join<L: $crate::IntoReference, R: $crate::IntoReference>(
                self,
                table: impl $crate::IntoTable,
                lhs: L,
                rhs: R,
            ) -> Self
            where
                R::Operand: $crate::table::ComparableWith<L::Operand>,
            {
                self.push_join($crate::parser::join_parser::parse_single_on_join(
                    $crate::operation_node::JoinType::RightJoin,
                    table,
                    lhs,
                    rhs,
                ))
            }

            /// Adds `full join table on lhs = rhs`, like [`inner_join`](Self::inner_join).
            ///
            /// Since v0.1.0.
            pub fn full_join<L: $crate::IntoReference, R: $crate::IntoReference>(
                self,
                table: impl $crate::IntoTable,
                lhs: L,
                rhs: R,
            ) -> Self
            where
                R::Operand: $crate::table::ComparableWith<L::Operand>,
            {
                self.push_join($crate::parser::join_parser::parse_single_on_join(
                    $crate::operation_node::JoinType::FullJoin,
                    table,
                    lhs,
                    rhs,
                ))
            }

            /// Adds `inner join table on ..` with the conditions the closure adds to its
            /// [`JoinBuilder`](crate::query_builder::JoinBuilder), joined with `and`. A closure that
            /// adds none makes `compile()` return [`Error::InvalidJoin`](crate::Error::InvalidJoin).
            ///
            /// Since v0.1.0.
            pub fn inner_join_on(
                self,
                table: impl $crate::IntoTable,
                build: impl FnOnce($crate::query_builder::JoinBuilder) -> $crate::query_builder::JoinBuilder,
            ) -> Self {
                self.push_join_with($crate::operation_node::JoinType::InnerJoin, table, build)
            }

            /// Adds `left join table on ..`, like [`inner_join_on`](Self::inner_join_on).
            ///
            /// Since v0.1.0.
            pub fn left_join_on(
                self,
                table: impl $crate::IntoTable,
                build: impl FnOnce($crate::query_builder::JoinBuilder) -> $crate::query_builder::JoinBuilder,
            ) -> Self {
                self.push_join_with($crate::operation_node::JoinType::LeftJoin, table, build)
            }

            /// Adds `right join table on ..`, like [`inner_join_on`](Self::inner_join_on).
            ///
            /// Since v0.1.0.
            pub fn right_join_on(
                self,
                table: impl $crate::IntoTable,
                build: impl FnOnce($crate::query_builder::JoinBuilder) -> $crate::query_builder::JoinBuilder,
            ) -> Self {
                self.push_join_with($crate::operation_node::JoinType::RightJoin, table, build)
            }

            /// Adds `full join table on ..`, like [`inner_join_on`](Self::inner_join_on).
            ///
            /// Since v0.1.0.
            pub fn full_join_on(
                self,
                table: impl $crate::IntoTable,
                build: impl FnOnce($crate::query_builder::JoinBuilder) -> $crate::query_builder::JoinBuilder,
            ) -> Self {
                self.push_join_with($crate::operation_node::JoinType::FullJoin, table, build)
            }

            fn push_join_with(
                self,
                join_type: $crate::operation_node::JoinType,
                table: impl $crate::IntoTable,
                build: impl FnOnce($crate::query_builder::JoinBuilder) -> $crate::query_builder::JoinBuilder,
            ) -> Self {
                let join = $crate::query_builder::JoinBuilder::build(&self.context, join_type, table, build);
                self.push_join(join)
            }

            fn push_join(mut self, join: $crate::Result<$crate::operation_node::JoinNode>) -> Self {
                if let Some(join) = $crate::query_builder::keep(&mut self.error, join) {
                    self.node.joins.push(join);
                }
                self
            }
        }
    };
}

/// Adds `returning`, `returning_all`, and `returning_expr` to a builder with `node.returning` and `error` fields.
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

            /// Adds the aliased expressions the closure returns to the `returning` clause, as
            /// [`select_expr`](crate::query_builder::SelectQueryBuilder::select_expr) does for a
            /// `select`. Calls to `returning` and `returning_expr` mix in any order.
            ///
            /// Since v0.1.0.
            pub fn returning_expr<I>(mut self, build: impl FnOnce(&$crate::ExpressionBuilder) -> I) -> Self
            where
                I: IntoIterator<Item = $crate::AliasedExpression>,
            {
                for item in build(&$crate::ExpressionBuilder::new(self.context.clone())) {
                    if let Some(alias) = $crate::query_builder::keep(&mut self.error, item.into_alias_node()) {
                        self.add_returning(vec![$crate::operation_node::SelectionNode {
                            selection: $crate::operation_node::SelectionNodeChild::Alias(alias),
                        }]);
                    }
                }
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

/// Adds `explain` and `modify_end` to a builder with `node.explain`, `context`, and `error`
/// fields; `$end` is the field of `node` that holds the SQL `modify_end` adds.
macro_rules! explain_methods {
    ($builder:ident, $end:ident) => {
        impl $builder {
            /// Puts `explain` before the query, with the `format` of the plan and the `options`
            /// between `explain` and the query, as in
            /// `explain(Some(ExplainFormat::Json), Some(sql::raw("analyze")))`. The result is the
            /// builder again: `compile()` returns the SQL of the `explain` statement, and `execute`
            /// returns the rows of the plan.
            ///
            /// Postgres writes `explain (analyze, format json) select ..`; MySQL and MariaDB write
            /// `explain analyze format=json select ..`; SQLite takes `options` only
            /// (`sql::raw("query plan")`) and refuses a `format` with
            /// [`Error::UnsupportedClause`](crate::Error::UnsupportedClause). The options are
            /// written as given, and the database rejects ones it does not know. Options that run
            /// the query (`analyze`) run a write for real.
            ///
            /// A later call replaces the format and the options. The `explain` is written only
            /// when the statement is the root of the query, not when it is a subquery.
            ///
            /// Since v0.5.0.
            pub fn explain(
                mut self,
                format: Option<$crate::ExplainFormat>,
                options: Option<$crate::Expression>,
            ) -> Self {
                let options = match options {
                    Some(options) => $crate::query_builder::keep(&mut self.error, options.into_node()),
                    None => None,
                };
                self.node.explain = Some($crate::operation_node::ExplainNode { format, options });
                self
            }

            /// Adds SQL at the end of the statement, after a space, as written: a comment, or a
            /// clause the builder has no method for (`sql::raw("for update")`). Calls add in
            /// order. The text is not checked, so it takes a string literal or an
            /// [`AssertSqlSafe`](crate::sql::AssertSqlSafe) text, as [`sql::raw`](crate::sql::raw)
            /// does.
            ///
            /// Since v0.5.0.
            pub fn modify_end(mut self, modifier: $crate::Expression) -> Self {
                if let Some(modifier) = $crate::query_builder::keep(&mut self.error, modifier.into_node()) {
                    self.node.$end.push(modifier);
                }
                self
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
                self.context.run(&query).await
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
            /// awaiting them. A database error ends the stream: it is yielded, and the next poll
            /// returns `None` and gives the connection back. A query that does not compile yields
            /// its error as the only item. With [`stream_as`](Self::stream_as), a row that cannot
            /// be decoded ends the stream the same way: the error is yielded, and the next poll
            /// reads and discards the rest of the result, gives the connection back, and returns
            /// `None`. A stream dropped right after that error, without the next poll, cancels
            /// the query instead (inside a transaction, it aborts the transaction).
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
pub(crate) use explain_methods;
pub(crate) use join_methods;
pub(crate) use returning_methods;
pub(crate) use where_methods;
