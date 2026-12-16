//! Mirrors Kysely's `query-builder/join-builder.ts`.

use super::{QueryContext, keep};
use crate::operation_node::{ExpressionNode, JoinNode, JoinType, OnNode, RawNode};
use crate::parser::binary_operation_parser::{and_condition, parse_referential_comparison, parse_value_comparison};
use crate::parser::reference_parser::IntoReference;
use crate::parser::table_parser::IntoTable;
use crate::parser::value_parser::IntoOperand;
use crate::{Error, Expression, ExpressionBuilder, Op, Result};

/// Builds the conditions of one join, in the callback of `inner_join_on` and its siblings. Each
/// call adds a condition, joined to the earlier ones with `and`; a join with no condition does
/// not compile.
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri_postgres::PostgresDialect;
///
/// let db = Kiseri::new(PostgresDialect::compile_only());
/// let query = db
///     .select_from("wizard")
///     .inner_join_on("spell", |join| {
///         join.on_ref("spell.wizard_id", "=", "wizard.id")
///             .on("spell.name", "in", ["Lumos", "Nox"])
///             .on_expr(|eb| eb.or([eb.cmp("spell.level", "<", 3), eb.cmp("wizard.year", ">", 5)]))
///     })
///     .select_all()
///     .compile()?;
/// assert_eq!(
///     query.sql,
///     concat!(
///         r#"select * from "wizard" inner join "spell" on "spell"."wizard_id" = "wizard"."id" "#,
///         r#"and "spell"."name" in ($1, $2) and ("spell"."level" < $3 or "wizard"."year" > $4)"#,
///     )
/// );
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct JoinBuilder {
    context: QueryContext,
    join_type: JoinType,
    table: Option<ExpressionNode>,
    on: Option<ExpressionNode>,
    error: Option<Error>,
}

impl JoinBuilder {
    /// Runs `build` on a builder for `table` and returns the join it makes, or the first error.
    pub(crate) fn build(
        context: &QueryContext,
        join_type: JoinType,
        table: impl IntoTable,
        build: impl FnOnce(Self) -> Self,
    ) -> Result<JoinNode> {
        let (table, error) = match table.into_table() {
            Ok(table) => (Some(table), None),
            Err(error) => (None, Some(error)),
        };
        build(Self {
            context: context.clone(),
            join_type,
            table,
            on: None,
            error,
        })
        .into_join()
    }

    /// Adds the condition `lhs op rhs`, with `rhs` read as a value, a list, an optional value, an
    /// [`Expression`], or a subquery, as in [`and_where`](crate::query_builder::SelectQueryBuilder::and_where).
    ///
    /// Since v0.1.0.
    pub fn on(self, lhs: impl IntoReference, op: impl TryInto<Op, Error: Into<Error>>, rhs: impl IntoOperand) -> Self {
        let condition = parse_value_comparison(lhs, op, rhs);
        self.push_on(condition)
    }

    /// Adds the condition `lhs op rhs` with `rhs` read as a column, as in
    /// `on_ref("spell.wizard_id", "=", "wizard.id")`.
    ///
    /// Since v0.1.0.
    pub fn on_ref(
        self,
        lhs: impl IntoReference,
        op: impl TryInto<Op, Error: Into<Error>>,
        rhs: impl IntoReference,
    ) -> Self {
        let condition = parse_referential_comparison(lhs, op, rhs);
        self.push_on(condition)
    }

    /// Adds the condition the closure builds.
    ///
    /// Since v0.1.0.
    pub fn on_expr(self, build: impl FnOnce(&ExpressionBuilder) -> Expression) -> Self {
        let condition = build(&ExpressionBuilder::new(self.context.clone())).into_node();
        self.push_on(condition)
    }

    /// Adds the condition `true`, which a lateral join needs when it has nothing to match on.
    ///
    /// Since v0.1.0.
    pub fn on_true(self) -> Self {
        self.push_on(Ok(ExpressionNode::Raw(RawNode::new("true", Vec::new()))))
    }

    fn push_on(mut self, condition: Result<ExpressionNode>) -> Self {
        if let Some(condition) = keep(&mut self.error, condition) {
            self.on = Some(and_condition(self.on.take(), condition));
        }
        self
    }

    fn into_join(self) -> Result<JoinNode> {
        if let Some(error) = self.error {
            return Err(error);
        }
        let (Some(table), Some(on)) = (self.table, self.on) else {
            return Err(Error::InvalidJoin {
                message: "a join callback added no condition; call `on`, `on_ref`, `on_expr`, or `on_true`".to_owned(),
            });
        };
        Ok(JoinNode {
            join_type: self.join_type,
            table,
            on: Some(OnNode { on }),
        })
    }
}
