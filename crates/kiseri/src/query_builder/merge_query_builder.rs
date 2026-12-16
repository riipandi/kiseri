//! Mirrors Kysely's `query-builder/merge-query-builder.ts`.

use super::{MergeResult, QueryContext, execute_methods, keep, returning_methods};
use crate::IntoWriteTable;
use crate::operation_node::{
    ColumnUpdateNode, ExpressionNode, JoinNode, JoinType, MergeAction, MergeMatch, MergeQueryNode, MergeWhenNode,
    RootNode, WithNode,
};
use crate::parser::binary_operation_parser::{parse_referential_comparison, parse_value_comparison};
use crate::parser::join_parser::parse_single_on_join;
use crate::parser::reference_parser::{IntoReference, parse_column_name};
use crate::parser::table_parser::IntoTable;
use crate::parser::value_parser::IntoOperand;
use crate::query_builder::JoinBuilder;
use crate::query_id::QueryId;
use crate::{CompiledQuery, Error, Expression, ExpressionBuilder, Op, Result};

/// Starts a `merge into` query: the target table is set, and [`using`](Self::using) or
/// [`using_on`](Self::using_on) names the source and moves on to the `when` branches.
///
/// Only Postgres runs `merge`; on SQLite `compile()` returns [`Error::UnsupportedClause`].
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri_postgres::PostgresDialect;
///
/// let db = Kiseri::new(PostgresDialect::compile_only());
/// let query = db
///     .merge_into("wizard")
///     .using("owl", "owl.wizard_id", "wizard.id")
///     .when_matched()
///     .then_delete()
///     .compile()?;
/// assert_eq!(
///     query.sql,
///     r#"merge into "wizard" using "owl" on "owl"."wizard_id" = "wizard"."id" when matched then delete"#
/// );
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct MergeQueryBuilder {
    context: QueryContext,
    with: Option<WithNode>,
    into: Option<ExpressionNode>,
    error: Option<Error>,
}

impl MergeQueryBuilder {
    pub(crate) fn new(context: QueryContext, table: impl IntoWriteTable) -> Self {
        let (into, error) = match table.into_aliased_table() {
            Ok(table) => (Some(table), None),
            Err(error) => (None, Some(error)),
        };
        Self {
            context,
            with: None,
            into,
            error,
        }
    }

    /// Starts the query with the `with` clause its creator carries.
    pub(crate) fn with_clause(mut self, with: Option<WithNode>, error: Option<Error>) -> Self {
        self.with = with;
        self.error = error.or(self.error);
        self
    }

    /// Sets the source: `using table on lhs = rhs`. `table` may carry an alias, or be an aliased
    /// subquery; `lhs` and `rhs` are column references. For more than one condition, use
    /// [`using_on`](Self::using_on).
    ///
    /// Since v0.1.0.
    pub fn using(self, table: impl IntoTable, lhs: &str, rhs: &str) -> WheneableMergeQueryBuilder {
        let using = parse_single_on_join(JoinType::Using, table, lhs, rhs);
        self.with_using(using)
    }

    /// Sets the source: `using table on ..`, with the conditions the closure adds to its
    /// [`JoinBuilder`], joined with `and`. A closure that adds none makes `compile()` return
    /// [`Error::InvalidJoin`].
    ///
    /// Since v0.1.0.
    pub fn using_on(
        self,
        table: impl IntoTable,
        build: impl FnOnce(JoinBuilder) -> JoinBuilder,
    ) -> WheneableMergeQueryBuilder {
        let using = JoinBuilder::build(&self.context, JoinType::Using, table, build);
        self.with_using(using)
    }

    fn with_using(mut self, using: Result<JoinNode>) -> WheneableMergeQueryBuilder {
        let using = keep(&mut self.error, using);
        WheneableMergeQueryBuilder {
            context: self.context,
            node: PartialMerge {
                with: self.with,
                into: self.into,
                using,
                whens: Vec::new(),
                returning: None,
            },
            error: self.error,
            query_id: QueryId::new(),
        }
    }
}

/// A [`MergeQueryNode`] whose target or source may have failed to parse; the error is kept in the
/// builder and `compile()` returns it before the node is read.
#[derive(Clone)]
struct PartialMerge {
    with: Option<WithNode>,
    into: Option<ExpressionNode>,
    using: Option<JoinNode>,
    whens: Vec<MergeWhenNode>,
    returning: Option<crate::operation_node::ReturningNode>,
}

/// A merge with its source set: add a `when` branch, `returning`, or run it.
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct WheneableMergeQueryBuilder {
    context: QueryContext,
    node: PartialMerge,
    error: Option<Error>,
    query_id: QueryId,
}

impl WheneableMergeQueryBuilder {
    /// Adds the branch `when matched`: a source row that has a target row. Finish it with
    /// [`then_delete`](MatchedThenableMergeQueryBuilder::then_delete),
    /// [`then_do_nothing`](MatchedThenableMergeQueryBuilder::then_do_nothing), or
    /// [`then_update_set`](MatchedThenableMergeQueryBuilder::then_update_set).
    ///
    /// Since v0.1.0.
    pub fn when_matched(self) -> MatchedThenableMergeQueryBuilder {
        self.matched(MergeMatch::Matched, None)
    }

    /// Adds the branch `when matched and lhs op rhs`, with `rhs` read as a value, a list, an
    /// optional value, an [`Expression`], or a subquery, as in
    /// [`and_where`](crate::query_builder::SelectQueryBuilder::and_where).
    ///
    /// Since v0.1.0.
    pub fn when_matched_and(
        self,
        lhs: impl IntoReference,
        op: impl TryInto<Op, Error: Into<Error>>,
        rhs: impl IntoOperand,
    ) -> MatchedThenableMergeQueryBuilder {
        self.matched(MergeMatch::Matched, Some(parse_value_comparison(lhs, op, rhs)))
    }

    /// Adds the branch `when matched and lhs op rhs`, with `rhs` read as a column.
    ///
    /// Since v0.1.0.
    pub fn when_matched_and_ref(
        self,
        lhs: impl IntoReference,
        op: impl TryInto<Op, Error: Into<Error>>,
        rhs: impl IntoReference,
    ) -> MatchedThenableMergeQueryBuilder {
        self.matched(MergeMatch::Matched, Some(parse_referential_comparison(lhs, op, rhs)))
    }

    /// Adds the branch `when matched and <condition>`, with the condition built by the closure.
    ///
    /// Since v0.1.0.
    pub fn when_matched_and_expr(
        self,
        build: impl FnOnce(&ExpressionBuilder) -> Expression,
    ) -> MatchedThenableMergeQueryBuilder {
        let condition = self.condition(build);
        self.matched(MergeMatch::Matched, Some(condition))
    }

    /// Adds the branch `when not matched by source`: a target row with no source row (Postgres
    /// 17 and later). It finishes like [`when_matched`](Self::when_matched).
    ///
    /// Since v0.1.0.
    pub fn when_not_matched_by_source(self) -> MatchedThenableMergeQueryBuilder {
        self.matched(MergeMatch::NotMatchedBySource, None)
    }

    /// Adds the branch `when not matched by source and lhs op rhs`, like
    /// [`when_matched_and`](Self::when_matched_and).
    ///
    /// Since v0.1.0.
    pub fn when_not_matched_by_source_and(
        self,
        lhs: impl IntoReference,
        op: impl TryInto<Op, Error: Into<Error>>,
        rhs: impl IntoOperand,
    ) -> MatchedThenableMergeQueryBuilder {
        self.matched(MergeMatch::NotMatchedBySource, Some(parse_value_comparison(lhs, op, rhs)))
    }

    /// Adds the branch `when not matched by source and lhs op rhs`, with `rhs` read as a column.
    ///
    /// Since v0.1.0.
    pub fn when_not_matched_by_source_and_ref(
        self,
        lhs: impl IntoReference,
        op: impl TryInto<Op, Error: Into<Error>>,
        rhs: impl IntoReference,
    ) -> MatchedThenableMergeQueryBuilder {
        self.matched(MergeMatch::NotMatchedBySource, Some(parse_referential_comparison(lhs, op, rhs)))
    }

    /// Adds the branch `when not matched by source and <condition>`, with the condition built by
    /// the closure.
    ///
    /// Since v0.1.0.
    pub fn when_not_matched_by_source_and_expr(
        self,
        build: impl FnOnce(&ExpressionBuilder) -> Expression,
    ) -> MatchedThenableMergeQueryBuilder {
        let condition = self.condition(build);
        self.matched(MergeMatch::NotMatchedBySource, Some(condition))
    }

    /// Adds the branch `when not matched`: a source row with no target row. Finish it with
    /// [`then_do_nothing`](NotMatchedThenableMergeQueryBuilder::then_do_nothing) or
    /// [`then_insert_values`](NotMatchedThenableMergeQueryBuilder::then_insert_values).
    ///
    /// Since v0.1.0.
    pub fn when_not_matched(self) -> NotMatchedThenableMergeQueryBuilder {
        NotMatchedThenableMergeQueryBuilder(self.matched(MergeMatch::NotMatched, None))
    }

    /// Adds the branch `when not matched and lhs op rhs`, like
    /// [`when_matched_and`](Self::when_matched_and).
    ///
    /// Since v0.1.0.
    pub fn when_not_matched_and(
        self,
        lhs: impl IntoReference,
        op: impl TryInto<Op, Error: Into<Error>>,
        rhs: impl IntoOperand,
    ) -> NotMatchedThenableMergeQueryBuilder {
        NotMatchedThenableMergeQueryBuilder(
            self.matched(MergeMatch::NotMatched, Some(parse_value_comparison(lhs, op, rhs))),
        )
    }

    /// Adds the branch `when not matched and lhs op rhs`, with `rhs` read as a column.
    ///
    /// Since v0.1.0.
    pub fn when_not_matched_and_ref(
        self,
        lhs: impl IntoReference,
        op: impl TryInto<Op, Error: Into<Error>>,
        rhs: impl IntoReference,
    ) -> NotMatchedThenableMergeQueryBuilder {
        NotMatchedThenableMergeQueryBuilder(
            self.matched(MergeMatch::NotMatched, Some(parse_referential_comparison(lhs, op, rhs))),
        )
    }

    /// Adds the branch `when not matched and <condition>`, with the condition built by the closure.
    ///
    /// Since v0.1.0.
    pub fn when_not_matched_and_expr(
        self,
        build: impl FnOnce(&ExpressionBuilder) -> Expression,
    ) -> NotMatchedThenableMergeQueryBuilder {
        let condition = self.condition(build);
        NotMatchedThenableMergeQueryBuilder(self.matched(MergeMatch::NotMatched, Some(condition)))
    }

    fn condition(&self, build: impl FnOnce(&ExpressionBuilder) -> Expression) -> Result<ExpressionNode> {
        build(&ExpressionBuilder::new(self.context.clone())).into_node()
    }

    fn matched(
        mut self,
        matched: MergeMatch,
        condition: Option<Result<ExpressionNode>>,
    ) -> MatchedThenableMergeQueryBuilder {
        let condition = condition.and_then(|condition| keep(&mut self.error, condition));
        MatchedThenableMergeQueryBuilder {
            builder: self,
            matched,
            condition,
        }
    }

    /// Compiles the query to SQL text and parameters, or returns the first input error. A merge
    /// with no `when` branch makes it return [`Error::InvalidMerge`].
    ///
    /// Since v0.1.0.
    pub fn compile(&self) -> Result<CompiledQuery> {
        let PartialMerge {
            with,
            into: Some(into),
            using: Some(using),
            whens,
            returning,
        } = self.node.clone()
        else {
            return Err(self.error.clone().unwrap_or(Error::InvalidMerge {
                message: "a merge needs a target and a source".to_owned(),
            }));
        };
        let root = RootNode::Merge(Box::new(MergeQueryNode {
            with,
            into,
            using,
            whens,
            returning,
        }));
        self.context.compile(&self.error, root, self.query_id)
    }
}

/// A `when matched` or `when not matched by source` branch that still needs its action.
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct MatchedThenableMergeQueryBuilder {
    builder: WheneableMergeQueryBuilder,
    matched: MergeMatch,
    condition: Option<ExpressionNode>,
}

impl MatchedThenableMergeQueryBuilder {
    /// Ends the branch with `then delete`.
    ///
    /// Since v0.1.0.
    pub fn then_delete(self) -> WheneableMergeQueryBuilder {
        self.finish(MergeAction::Delete)
    }

    /// Ends the branch with `then do nothing` (Postgres 15 and later).
    ///
    /// Since v0.1.0.
    pub fn then_do_nothing(self) -> WheneableMergeQueryBuilder {
        self.finish(MergeAction::DoNothing)
    }

    /// Ends the branch with `then update set ..`, with the assignments the closure adds to its
    /// [`MergeSetBuilder`]. A closure that adds none makes `compile()` return
    /// [`Error::InvalidMerge`].
    ///
    /// Since v0.1.0.
    pub fn then_update_set(self, build: impl FnOnce(MergeSetBuilder) -> MergeSetBuilder) -> WheneableMergeQueryBuilder {
        let set = build(MergeSetBuilder::new(self.builder.context.clone()));
        let action = set.into_items("`update set` assigns no column").map(|items| {
            MergeAction::Update(
                items
                    .into_iter()
                    .map(|(column, value)| ColumnUpdateNode {
                        column: ExpressionNode::Column(parse_column_name(&column)),
                        value,
                    })
                    .collect(),
            )
        });
        self.finish_with(action)
    }

    fn finish(self, action: MergeAction) -> WheneableMergeQueryBuilder {
        self.finish_with(Ok(action))
    }

    fn finish_with(self, action: Result<MergeAction>) -> WheneableMergeQueryBuilder {
        let Self {
            mut builder,
            matched,
            condition,
        } = self;
        if let Some(action) = keep(&mut builder.error, action) {
            builder.node.whens.push(MergeWhenNode {
                matched,
                condition,
                action,
            });
        }
        builder
    }
}

/// A `when not matched` branch that still needs its action.
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct NotMatchedThenableMergeQueryBuilder(MatchedThenableMergeQueryBuilder);

impl NotMatchedThenableMergeQueryBuilder {
    /// Ends the branch with `then do nothing` (Postgres 15 and later).
    ///
    /// Since v0.1.0.
    pub fn then_do_nothing(self) -> WheneableMergeQueryBuilder {
        self.0.then_do_nothing()
    }

    /// Ends the branch with `then insert (columns) values (..)`, with the values the closure adds
    /// to its [`MergeSetBuilder`]. A closure that adds none makes `compile()` return
    /// [`Error::InvalidMerge`].
    ///
    /// Since v0.1.0.
    pub fn then_insert_values(
        self,
        build: impl FnOnce(MergeSetBuilder) -> MergeSetBuilder,
    ) -> WheneableMergeQueryBuilder {
        let set = build(MergeSetBuilder::new(self.0.builder.context.clone()));
        let action = set.into_items("`insert` has no values").map(|items| {
            let (columns, values) = items
                .into_iter()
                .map(|(column, value)| (parse_column_name(&column), value))
                .unzip();
            MergeAction::Insert { columns, values }
        });
        self.0.finish_with(action)
    }
}

/// Collects the `column = value` pairs of a merge `update set` or `insert`, in the closure that
/// [`then_update_set`](MatchedThenableMergeQueryBuilder::then_update_set) and
/// [`then_insert_values`](NotMatchedThenableMergeQueryBuilder::then_insert_values) take. A column
/// is a plain name, with no table: Postgres refuses a qualified column there.
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri_postgres::PostgresDialect;
///
/// let db = Kiseri::new(PostgresDialect::compile_only());
/// let query = db
///     .merge_into("wizard")
///     .using("owl", "owl.wizard_id", "wizard.id")
///     .when_matched()
///     .then_update_set(|set| set.set("pet", "Hedwig").set_expr("last_name", |eb| eb.ref_("owl.name")))
///     .when_not_matched()
///     .then_insert_values(|set| set.set("first_name", "Harry").set_expr("pet", |eb| eb.ref_("owl.name")))
///     .compile()?;
/// assert_eq!(
///     query.sql,
///     concat!(
///         r#"merge into "wizard" using "owl" on "owl"."wizard_id" = "wizard"."id" "#,
///         r#"when matched then update set "pet" = $1, "last_name" = "owl"."name" "#,
///         r#"when not matched then insert ("first_name", "pet") values ($2, "owl"."name")"#,
///     )
/// );
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct MergeSetBuilder {
    context: QueryContext,
    items: Vec<(String, ExpressionNode)>,
    error: Option<Error>,
}

impl MergeSetBuilder {
    fn new(context: QueryContext) -> Self {
        Self {
            context,
            items: Vec::new(),
            error: None,
        }
    }

    /// Adds `column = value`. `value` is a value, an optional value, an [`Expression`], or a
    /// subquery.
    ///
    /// Since v0.1.0.
    pub fn set(mut self, column: &str, value: impl IntoOperand) -> Self {
        if let Some(value) = keep(&mut self.error, value.into_operand()) {
            self.items.push((column.to_owned(), value));
        }
        self
    }

    /// Adds `column = <expression>`, with the expression built by the closure, as in
    /// `set_expr("first_name", |eb| eb.ref_("owl.name"))`.
    ///
    /// Since v0.1.0.
    pub fn set_expr(self, column: &str, build: impl FnOnce(&ExpressionBuilder) -> Expression) -> Self {
        let value = build(&ExpressionBuilder::new(self.context.clone()));
        self.set(column, value)
    }

    fn into_items(self, empty: &str) -> Result<Vec<(String, ExpressionNode)>> {
        if let Some(error) = self.error {
            return Err(error);
        }
        if self.items.is_empty() {
            return Err(Error::InvalidMerge {
                message: empty.to_owned(),
            });
        }
        Ok(self.items)
    }
}

returning_methods!(WheneableMergeQueryBuilder);

impl WheneableMergeQueryBuilder {
    /// Runs the query and returns the number of rows the merge changed (0 when the driver cannot
    /// say). Rows from a `returning` clause are dropped; use `execute` for them.
    ///
    /// Since v0.1.0.
    pub async fn execute_result(&self) -> Result<MergeResult> {
        let result = self.run().await?;
        Ok(MergeResult {
            num_changed_rows: result.num_affected_rows.unwrap_or(0),
        })
    }
}

execute_methods!(WheneableMergeQueryBuilder);
