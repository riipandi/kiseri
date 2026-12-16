//! Mirrors Kysely's `query-builder/json-path-builder.ts`.

use crate::operation_node::{
    ExpressionNode, JsonOperatorChainNode, JsonPathLegKind, JsonPathLegNode, JsonPathNode, JsonReferenceNode,
    JsonTraversal, Op, OperatorNode, ValueNode,
};
use crate::parser::reference_parser::{IntoReference, parse_string_reference};
use crate::parser::value_parser::IntoOperand;
use crate::{AliasedExpression, Expression, Result, Value};

/// The operator that starts a JSON traversal in [`ExpressionBuilder::ref_json`], Kysely's
/// `'->' | '->>' | '->$' | '->>$'`.
///
/// `Arrow` and `ArrowText` write one operator per step (`"profile"->'auth'->>'roles'`) and run on
/// Postgres and SQLite. `ArrowPath` and `ArrowTextPath` write one path string
/// (`"profile"->>'$."auth"."roles"'`), which only SQLite (and MySQL) reads: a Postgres compiler
/// refuses it with [`Error::UnsupportedClause`](crate::Error::UnsupportedClause).
///
/// Since v0.1.0.
///
/// [`ExpressionBuilder::ref_json`]: crate::ExpressionBuilder::ref_json
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JsonOp {
    /// `->`: each step returns JSON.
    Arrow,
    /// `->>`: the last step returns text.
    ArrowText,
    /// `->` before a path string: `->'$."a"[0]'`.
    ArrowPath,
    /// `->>` before a path string: `->>'$."a"[0]'`.
    ArrowTextPath,
}

/// A JSON column and the steps taken into it, from [`ExpressionBuilder::ref_json`].
///
/// `key` adds an object member and `at` an array position. The builder stands wherever a column
/// does: in `select_expr` after `as_`, as the left side of a comparison, in `order_by`, and as an
/// operand. A member name is written into the SQL as an escaped string literal, never as raw text.
///
/// ```
/// # use kiseri::{JsonOp, Kiseri};
/// # use kiseri_postgres::PostgresDialect;
/// # let db = Kiseri::new(PostgresDialect::compile_only());
/// let query = db
///     .select_from("person_metadata")
///     .select_expr(|eb| [eb.ref_json("profile", JsonOp::ArrowText).key("auth").key("roles").as_("roles")])
///     .compile()?;
/// assert_eq!(
///     query.sql,
///     r#"select "profile"->E'auth'->>E'roles' as "roles" from "person_metadata""#
/// );
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// Since v0.1.0.
///
/// [`ExpressionBuilder::ref_json`]: crate::ExpressionBuilder::ref_json
#[derive(Clone, Debug)]
pub struct JsonPathBuilder {
    node: Result<JsonReferenceNode>,
}

impl JsonPathBuilder {
    pub(crate) fn new(reference: &str, op: JsonOp) -> Self {
        let node = parse_string_reference(reference).map(|reference| {
            let traversal = match op {
                JsonOp::Arrow | JsonOp::ArrowText => JsonTraversal::OperatorChain(JsonOperatorChainNode {
                    operator: OperatorNode {
                        operator: if op == JsonOp::Arrow { Op::Arrow } else { Op::ArrowText },
                    },
                    values: Vec::new(),
                }),
                JsonOp::ArrowPath | JsonOp::ArrowTextPath => JsonTraversal::Path(JsonPathNode {
                    in_operator: Some(OperatorNode {
                        operator: if op == JsonOp::ArrowPath {
                            Op::Arrow
                        } else {
                            Op::ArrowText
                        },
                    }),
                    path_legs: Vec::new(),
                }),
            };
            JsonReferenceNode { reference, traversal }
        });
        Self { node }
    }

    /// Takes the object member `key`.
    ///
    /// Since v0.1.0.
    pub fn key(self, key: &str) -> Self {
        self.step(JsonPathLegKind::Member, Value::Text(key.to_owned()))
    }

    /// Takes the array element at `index`; a negative index counts from the end where the
    /// database reads it that way.
    ///
    /// Since v0.1.0.
    pub fn at(self, index: i64) -> Self {
        self.step(JsonPathLegKind::ArrayLocation, Value::I64(index))
    }

    /// Takes the array element `offset` places from the end: SQLite's `[#-offset]`, so
    /// `at_from_end(1)` is the last one. Kysely spells it `.at('#-1')`.
    ///
    /// In an operator chain (`Arrow`, `ArrowText`) the position is written as text, which no
    /// database reads as a position; use it with `ArrowPath` or `ArrowTextPath`.
    ///
    /// Since v0.1.0.
    pub fn at_from_end(self, offset: u32) -> Self {
        self.step(JsonPathLegKind::ArrayLocation, Value::Text(format!("#-{offset}")))
    }

    /// Gives the traversal an alias for `select_expr`.
    ///
    /// Since v0.1.0.
    pub fn as_(self, alias: &str) -> AliasedExpression {
        Expression::from(self).as_(alias)
    }

    fn step(mut self, kind: JsonPathLegKind, value: Value) -> Self {
        if let Ok(node) = &mut self.node {
            match &mut node.traversal {
                JsonTraversal::Path(path) => path.path_legs.push(JsonPathLegNode {
                    kind,
                    value: match value {
                        Value::Text(text) => text,
                        Value::I64(number) => number.to_string(),
                        other => format!("{other:?}"),
                    },
                }),
                JsonTraversal::OperatorChain(chain) => chain.values.push(ValueNode { value, immediate: true }),
            }
        }
        self
    }
}

impl From<JsonPathBuilder> for Expression {
    fn from(builder: JsonPathBuilder) -> Self {
        Expression::from_result(builder.node.map(|node| ExpressionNode::JsonReference(Box::new(node))))
    }
}

impl IntoReference for JsonPathBuilder {
    type Operand = crate::table::Untyped;

    fn into_reference(self) -> Result<ExpressionNode> {
        Expression::from(self).into_node()
    }
}

impl IntoOperand for JsonPathBuilder {
    fn into_operand(self) -> Result<ExpressionNode> {
        Expression::from(self).into_node()
    }
}
