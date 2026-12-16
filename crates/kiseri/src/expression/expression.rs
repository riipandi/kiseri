//! Stands for Kysely's `Expression` and `ExpressionWrapper`.

use super::AliasedExpression;
use crate::Result;
use crate::operation_node::ExpressionNode;

/// A piece of SQL built by an [`ExpressionBuilder`](super::ExpressionBuilder) or a [`sql`](crate::sql)
/// helper: a condition, a column, a value, or raw SQL.
///
/// An input mistake made while building one (an unknown operator, a malformed reference) stays in
/// the expression and is returned by `compile()` of the query that uses it.
///
/// Since v0.1.0.
#[derive(Clone, Debug)]
pub struct Expression {
    node: Result<ExpressionNode>,
}

impl Expression {
    /// Gives the expression an alias: `expression as "alias"`. The result goes to `select_expr`
    /// or, for a subquery or raw SQL, to `select_from` and the join methods.
    ///
    /// ```
    /// use kiseri::{Kiseri, sql};
    /// use kiseri_sqlite::SqliteDialect;
    ///
    /// let db = Kiseri::new(SqliteDialect::compile_only());
    /// let query = db
    ///     .select_from("wizard")
    ///     .select_expr(|_| [sql::raw("1").as_("one")])
    ///     .compile()?;
    /// assert_eq!(query.sql, r#"select 1 as "one" from "wizard""#);
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    pub fn as_(self, alias: &str) -> AliasedExpression {
        AliasedExpression::new(self.node, alias)
    }

    /// The expression's node, or the first input error it holds: Kysely's `toOperationNode`. A
    /// helper in a dialect crate reads a query's selections through it.
    ///
    /// ```
    /// use kiseri::operation_node::ExpressionNode;
    /// use kiseri::sql;
    ///
    /// let node = sql::raw("now()").to_operation_node()?;
    /// assert!(matches!(node, ExpressionNode::Raw(_)));
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    pub fn to_operation_node(&self) -> Result<ExpressionNode> {
        self.node.clone()
    }

    pub(crate) fn new(node: ExpressionNode) -> Self {
        Self { node: Ok(node) }
    }

    pub(crate) fn from_result(node: Result<ExpressionNode>) -> Self {
        Self { node }
    }

    pub(crate) fn into_node(self) -> Result<ExpressionNode> {
        self.node
    }
}
