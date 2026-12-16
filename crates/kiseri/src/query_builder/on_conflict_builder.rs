//! Mirrors Kysely's `query-builder/on-conflict-builder.ts`.

use super::{QueryContext, keep};
use crate::operation_node::{ExpressionNode, OnConflictNode, WhereNode};
use crate::parser::binary_operation_parser::{
    and_condition, parse_typed_referential_comparison, parse_typed_value_comparison,
};
use crate::parser::identifier;
use crate::parser::reference_parser::{IntoNames, IntoReference, parse_column_name};
use crate::parser::update_set_parser::{parse_expression_update, parse_update};
use crate::table::{ComparableWith, OperandFor};
use crate::{Error, Expression, ExpressionBuilder, Op, Result};

/// Builds the `on conflict` clause of an insert, in the closure that
/// [`InsertQueryBuilder::on_conflict`](super::InsertQueryBuilder::on_conflict) takes.
///
/// A clause names its target (`column`, `columns`, `constraint`, or `expression`), then its action
/// (`do_nothing`, or `do_update_set` followed by `set` and `set_expr`). A clause with no action, or
/// with both, or with an update that sets nothing, or with more than one kind of target, makes
/// `compile()` return [`Error::InvalidOnConflict`].
///
/// ```
/// # use kiseri::Kiseri;
/// # use kiseri_postgres::PostgresDialect;
/// # let db = Kiseri::new(PostgresDialect::compile_only());
/// let query = db
///     .insert_into("house")
///     .values([("name", "Gryffindor".into()), ("founder", "Godric Gryffindor".into())])
///     .on_conflict(|oc| {
///         oc.column("name")
///             .do_update_set()
///             .set_expr("founder", |eb| eb.ref_("excluded.founder"))
///     })
///     .compile()?;
/// assert_eq!(
///     query.sql,
///     concat!(
///         r#"insert into "house" ("name", "founder") values ($1, $2) "#,
///         r#"on conflict ("name") do update set "founder" = "excluded"."founder""#,
///     )
/// );
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct OnConflictBuilder {
    context: QueryContext,
    node: OnConflictNode,
    error: Option<Error>,
}

impl OnConflictBuilder {
    pub(crate) fn new(context: QueryContext) -> Self {
        Self {
            context,
            node: OnConflictNode {
                columns: Vec::new(),
                constraint: None,
                index_expression: None,
                index_where: None,
                updates: None,
                update_where: None,
                do_nothing: false,
            },
            error: None,
        }
    }

    /// Adds a column to the conflict target: `on conflict ("name")`.
    ///
    /// Since v0.1.0.
    pub fn column(mut self, column: &str) -> Self {
        self.node.columns.push(parse_column_name(column));
        self
    }

    /// Adds columns to the conflict target: `on conflict ("first_name", "last_name")`.
    ///
    /// Since v0.1.0.
    pub fn columns(mut self, columns: impl IntoNames) -> Self {
        self.node
            .columns
            .extend(columns.into_bare_names().iter().map(|name| parse_column_name(name)));
        self
    }

    /// Names a constraint as the conflict target: `on conflict on constraint "name"`. SQLite has
    /// no such syntax, so `compile()` fails there with [`Error::UnsupportedClause`].
    ///
    /// Since v0.1.0.
    pub fn constraint(mut self, name: &str) -> Self {
        self.node.constraint = Some(identifier(name));
        self
    }

    /// Uses an index expression as the conflict target: `on conflict (lower("name"))`.
    ///
    /// Since v0.1.0.
    pub fn expression(mut self, expression: impl Into<Expression>) -> Self {
        if let Some(node) = keep(&mut self.error, expression.into().into_node()) {
            self.node.index_expression = Some(node);
        }
        self
    }

    /// Adds a condition `lhs op rhs`, joined to the earlier ones with `and`. Before an action it
    /// is the condition on the target index, `on conflict ("name") where ..`; after
    /// [`do_update_set`](Self::do_update_set) it is the condition the update needs,
    /// `do update set .. where ..`. `rhs` is read as in
    /// [`and_where`](super::SelectQueryBuilder::and_where).
    ///
    /// Since v0.1.0.
    pub fn and_where<L: IntoReference>(
        self,
        lhs: L,
        op: impl TryInto<Op, Error: Into<Error>>,
        rhs: impl OperandFor<L::Operand>,
    ) -> Self {
        let condition = parse_typed_value_comparison(lhs, op, rhs);
        self.push_where(condition)
    }

    /// Adds a condition `lhs op rhs` where `rhs` is a column, as in
    /// `and_where_ref("excluded.name", "!=", "pet.name")`, to the index or the update like
    /// [`and_where`](Self::and_where).
    ///
    /// Since v0.1.0.
    pub fn and_where_ref<L: IntoReference, R: IntoReference>(
        self,
        lhs: L,
        op: impl TryInto<Op, Error: Into<Error>>,
        rhs: R,
    ) -> Self
    where
        R::Operand: ComparableWith<L::Operand>,
    {
        let condition = parse_typed_referential_comparison(lhs, op, rhs);
        self.push_where(condition)
    }

    /// Adds the condition the closure builds, to the index or the update like
    /// [`and_where`](Self::and_where).
    ///
    /// Since v0.1.0.
    pub fn and_where_expr(self, build: impl FnOnce(&ExpressionBuilder) -> Expression) -> Self {
        let condition = build(&ExpressionBuilder::new(self.context.clone())).into_node();
        self.push_where(condition)
    }

    fn push_where(mut self, condition: Result<ExpressionNode>) -> Self {
        if let Some(condition) = keep(&mut self.error, condition) {
            let slot = if self.node.updates.is_some() {
                &mut self.node.update_where
            } else {
                &mut self.node.index_where
            };
            let existing = slot.take().map(|n| n.where_);
            *slot = Some(WhereNode {
                where_: and_condition(existing, condition),
            });
        }
        self
    }

    /// Makes the action `do nothing`.
    ///
    /// Since v0.1.0.
    pub fn do_nothing(mut self) -> Self {
        self.node.do_nothing = true;
        self
    }

    /// Makes the action `do update set`, which [`set`](Self::set) and
    /// [`set_expr`](Self::set_expr) fill. Conditions added after it belong to the update.
    ///
    /// Since v0.1.0.
    pub fn do_update_set(mut self) -> Self {
        self.node.updates.get_or_insert_with(Vec::new);
        self
    }

    /// Adds the assignment `column = value` to the update, and makes the action
    /// `do update set`. `value` is read as in
    /// [`UpdateQueryBuilder::set`](super::UpdateQueryBuilder::set).
    ///
    /// Since v0.1.0.
    pub fn set<C: IntoReference>(mut self, column: C, value: impl OperandFor<C::Operand>) -> Self {
        if let Some(update) = keep(&mut self.error, parse_update(column, value)) {
            self.node.updates.get_or_insert_with(Vec::new).push(update);
        }
        self
    }

    /// Adds the assignment `column = <expression>` to the update, with the expression built by the
    /// closure: `set_expr("name", |eb| eb.ref_("excluded.name"))` reads the row that was not
    /// inserted.
    ///
    /// Since v0.1.0.
    pub fn set_expr(
        mut self,
        column: impl IntoReference,
        build: impl FnOnce(&ExpressionBuilder) -> Expression,
    ) -> Self {
        let value = build(&ExpressionBuilder::new(self.context.clone()));
        if let Some(update) = keep(&mut self.error, parse_expression_update(column, value)) {
            self.node.updates.get_or_insert_with(Vec::new).push(update);
        }
        self
    }

    /// The clause, or the first input error.
    pub(crate) fn into_node(self) -> Result<OnConflictNode> {
        match self.error {
            Some(error) => Err(error),
            None => Ok(self.node),
        }
    }
}
