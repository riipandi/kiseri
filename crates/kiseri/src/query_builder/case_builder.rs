//! Mirrors Kysely's `query-builder/case-builder.ts`.

use std::marker::PhantomData;

use super::{QueryContext, keep};
use crate::operation_node::{CaseNode, ExpressionNode, WhenNode};
use crate::parser::binary_operation_parser::{parse_referential_comparison, parse_value_comparison};
use crate::parser::reference_parser::IntoReference;
use crate::parser::value_parser::{IntoOperand, parse_safe_immediate_value, parse_value};
use crate::{Error, Expression, ExpressionBuilder, Op, Result, Value};

/// Marks a `case when condition then ..` builder, from
/// [`ExpressionBuilder::case`](crate::ExpressionBuilder::case): each `when` takes a condition.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug)]
pub struct SearchedCase;

/// Marks a `case value when other then ..` builder, from
/// [`ExpressionBuilder::case_value`](crate::ExpressionBuilder::case_value): each `when` takes a
/// value compared with the case value.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug)]
pub struct SimpleCase;

/// What every state of the builder holds.
#[derive(Clone)]
struct CaseState {
    context: QueryContext,
    node: CaseNode,
    error: Option<Error>,
}

impl CaseState {
    fn new(context: QueryContext, value: Option<Result<ExpressionNode>>) -> Self {
        let mut error = None;
        let value = value.and_then(|value| keep(&mut error, value)).map(Box::new);
        Self {
            context,
            node: CaseNode {
                value,
                when: Vec::new(),
                else_: None,
                is_statement: false,
            },
            error,
        }
    }

    fn when(mut self, condition: Result<ExpressionNode>) -> Self {
        if let Some(condition) = keep(&mut self.error, condition) {
            self.node.when.push(WhenNode {
                condition: Box::new(condition),
                result: None,
            });
        }
        self
    }

    fn when_expr(self, build: impl FnOnce(&ExpressionBuilder) -> Expression) -> Self {
        let condition = build(&ExpressionBuilder::new(self.context.clone())).into_node();
        self.when(condition)
    }

    fn then(mut self, result: Result<ExpressionNode>) -> Self {
        if let Some(result) = keep(&mut self.error, result)
            && let Some(when) = self.node.when.last_mut()
        {
            when.result = Some(Box::new(result));
        }
        self
    }

    fn else_(mut self, result: Result<ExpressionNode>) -> Self {
        if let Some(result) = keep(&mut self.error, result) {
            self.node.else_ = Some(Box::new(result));
        }
        self
    }

    fn end(mut self, is_statement: bool) -> Expression {
        self.node.is_statement = is_statement;
        Expression::from_result(match self.error {
            Some(error) => Err(error),
            None => Ok(ExpressionNode::Case(Box::new(self.node))),
        })
    }
}

/// A number, a boolean, or `null` is written into the SQL; any other value is bound.
fn parse_result_value(value: Value) -> Result<ExpressionNode> {
    match value {
        Value::Null | Value::Bool(_) | Value::I64(_) | Value::F64(_) => parse_safe_immediate_value(value),
        value => Ok(parse_value(value)),
    }
}

macro_rules! when_methods {
    ($builder:ident, $then:ident) => {
        impl $builder<SearchedCase> {
            /// Adds `when lhs op rhs`, with `rhs` read as a value, a list, an optional value, an
            /// [`Expression`], or a subquery, as in
            /// [`and_where`](super::SelectQueryBuilder::and_where).
            ///
            /// Since v0.1.0.
            pub fn when(
                self,
                lhs: impl IntoReference,
                op: impl TryInto<Op, Error: Into<Error>>,
                rhs: impl IntoOperand,
            ) -> $then<SearchedCase> {
                $then::new(self.state.when(parse_value_comparison(lhs, op, rhs)))
            }

            /// Adds `when lhs op rhs` with `rhs` read as a column.
            ///
            /// Since v0.1.0.
            pub fn when_ref(
                self,
                lhs: impl IntoReference,
                op: impl TryInto<Op, Error: Into<Error>>,
                rhs: impl IntoReference,
            ) -> $then<SearchedCase> {
                $then::new(self.state.when(parse_referential_comparison(lhs, op, rhs)))
            }

            /// Adds `when` with the condition the closure builds.
            ///
            /// Since v0.1.0.
            pub fn when_expr(self, build: impl FnOnce(&ExpressionBuilder) -> Expression) -> $then<SearchedCase> {
                $then::new(self.state.when_expr(build))
            }
        }

        impl $builder<SimpleCase> {
            /// Adds `when value`, compared with the case value. `value` is bound as a parameter
            /// unless it is an [`Expression`] or a subquery.
            ///
            /// Since v0.1.0.
            pub fn when(self, value: impl IntoOperand) -> $then<SimpleCase> {
                $then::new(self.state.when(value.into_operand()))
            }
        }
    };
}

/// The start of a `case` expression, or the state after a `then`: the next step is a `when`.
///
/// `when` takes a condition after [`ExpressionBuilder::case`](crate::ExpressionBuilder::case) and
/// a value after [`case_value`](crate::ExpressionBuilder::case_value); a `then` always follows,
/// then more `when` steps, an `else_`, or the end, so a case with no `when` or a `when` with no
/// `then` cannot be written.
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri_postgres::PostgresDialect;
///
/// let db = Kiseri::new(PostgresDialect::compile_only());
/// let query = db
///     .select_from("wizard")
///     .select_expr(|eb| {
///         [eb.case()
///             .when("house_id", "=", 1)
///             .then("brave")
///             .when("house_id", "=", 4)
///             .then("cunning")
///             .else_(Value::Null)
///             .end()
///             .as_("trait")]
///     })
///     .compile()?;
/// assert_eq!(
///     query.sql,
///     r#"select case when "house_id" = $1 then $2 when "house_id" = $3 then $4 else null end as "trait" from "wizard""#
/// );
/// # use kiseri::Value;
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// Since v0.1.0.
pub struct CaseBuilder<K> {
    state: CaseState,
    kind: PhantomData<K>,
}

impl<K> CaseBuilder<K> {
    pub(crate) fn new(context: QueryContext, value: Option<Result<ExpressionNode>>) -> Self {
        Self {
            state: CaseState::new(context, value),
            kind: PhantomData,
        }
    }
}

/// The state after a `when`: the next step is a `then`.
///
/// Since v0.1.0.
pub struct CaseThenBuilder<K> {
    state: CaseState,
    kind: PhantomData<K>,
}

impl<K> CaseThenBuilder<K> {
    fn new(state: CaseState) -> Self {
        Self {
            state,
            kind: PhantomData,
        }
    }

    /// Adds the result `then value`. A number, a boolean, or `null` (`Value::Null` or `None`) is
    /// written into the SQL; text and other values are bound. For a subquery or an expression,
    /// use [`then_expr`](Self::then_expr).
    ///
    /// Since v0.1.0.
    pub fn then(self, value: impl Into<Value>) -> CaseWhenBuilder<K> {
        CaseWhenBuilder::new(self.state.then(parse_result_value(value.into())))
    }

    /// Adds the result `then expression`: an [`Expression`], a subquery, or a value bound as a
    /// parameter (a number stays a parameter here, unlike with [`then`](Self::then)).
    ///
    /// Since v0.1.0.
    pub fn then_expr(self, expression: impl IntoOperand) -> CaseWhenBuilder<K> {
        CaseWhenBuilder::new(self.state.then(expression.into_operand()))
    }

    /// Adds the result `then column`.
    ///
    /// Since v0.1.0.
    pub fn then_ref(self, reference: impl IntoReference) -> CaseWhenBuilder<K> {
        CaseWhenBuilder::new(self.state.then(reference.into_reference()))
    }
}

/// The state after a `then`: the next step is another `when`, an `else_`, or the end.
///
/// Since v0.1.0.
pub struct CaseWhenBuilder<K> {
    state: CaseState,
    kind: PhantomData<K>,
}

impl<K> CaseWhenBuilder<K> {
    fn new(state: CaseState) -> Self {
        Self {
            state,
            kind: PhantomData,
        }
    }

    /// Adds `else value`, written as [`then`](CaseThenBuilder::then) writes its result.
    ///
    /// Since v0.1.0.
    pub fn else_(self, value: impl Into<Value>) -> CaseEndBuilder {
        CaseEndBuilder {
            state: self.state.else_(parse_result_value(value.into())),
        }
    }

    /// Adds `else expression`, as [`then_expr`](CaseThenBuilder::then_expr) adds its result.
    ///
    /// Since v0.1.0.
    pub fn else_expr(self, expression: impl IntoOperand) -> CaseEndBuilder {
        CaseEndBuilder {
            state: self.state.else_(expression.into_operand()),
        }
    }

    /// Adds `else column`.
    ///
    /// Since v0.1.0.
    pub fn else_ref(self, reference: impl IntoReference) -> CaseEndBuilder {
        CaseEndBuilder {
            state: self.state.else_(reference.into_reference()),
        }
    }

    /// Ends the case with `end`.
    ///
    /// Since v0.1.0.
    pub fn end(self) -> Expression {
        self.state.end(false)
    }

    /// Ends the case with `end case`.
    ///
    /// Since v0.1.0.
    pub fn end_case(self) -> Expression {
        self.state.end(true)
    }
}

/// The state after an `else`: the case can only end.
///
/// Since v0.1.0.
pub struct CaseEndBuilder {
    state: CaseState,
}

impl CaseEndBuilder {
    /// Ends the case with `end`.
    ///
    /// Since v0.1.0.
    pub fn end(self) -> Expression {
        self.state.end(false)
    }

    /// Ends the case with `end case`.
    ///
    /// Since v0.1.0.
    pub fn end_case(self) -> Expression {
        self.state.end(true)
    }
}

when_methods!(CaseBuilder, CaseThenBuilder);
when_methods!(CaseWhenBuilder, CaseThenBuilder);
