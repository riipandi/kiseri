//! Stands for Kysely's `Expression` and `ExpressionWrapper`.

use super::AliasedExpression;
use crate::operation_node::{ExpressionNode, RawNode, RootNode};
use crate::{FromRow, QueryCreator, QueryId, Result, Row};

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

    /// Runs the expression as a whole statement and returns its rows, as Kysely's
    /// `` sql`...`.execute(db) `` does. `db` is a [`Kiseri`](crate::Kiseri), a transaction, a
    /// connection, or the `&QueryCreator` a Rust migration receives; inside a transaction the
    /// statement runs on its connection. The plugins of `db` rewrite the statement and its rows
    /// as they do for a builder.
    ///
    /// A statement that returns no row (DDL, or a write without `returning`) returns an empty
    /// list. The text of [`sql::raw`](crate::sql::raw) is sent as written; values are bound
    /// parameters. Executing a fragment that is not a statement (`sql::val(1)`) is the caller's
    /// mistake and fails in the database.
    ///
    /// Returns [`Error::NoDriver`](crate::Error::NoDriver) when the dialect is `compile_only()`,
    /// and the input error an expression holds, such as a malformed `sql::ref_`.
    ///
    /// ```no_run
    /// use kiseri::{Kiseri, sql};
    /// # async fn run(db: Kiseri) -> kiseri::Result<()> {
    /// sql::raw("create view gryffindor as select * from wizard where house_id = 1")
    ///     .execute(&db)
    ///     .await?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// Since v0.1.0.
    pub async fn execute(&self, db: &QueryCreator) -> Result<Vec<Row>> {
        self.run(db).await
    }

    /// Runs the expression as [`execute`](Self::execute) does and decodes each row as `T`.
    ///
    /// ```no_run
    /// use kiseri::{FromRow, Kiseri, Result, Row, sql};
    ///
    /// struct Count {
    ///     total: i64,
    /// }
    ///
    /// impl FromRow for Count {
    ///     fn from_row(row: &Row) -> Result<Self> {
    ///         Ok(Self { total: row.get("total")? })
    ///     }
    /// }
    ///
    /// # async fn run(db: Kiseri) -> kiseri::Result<()> {
    /// let counts: Vec<Count> = sql::raw("select count(*) as total from wizard")
    ///     .execute_as(&db)
    ///     .await?;
    /// # let _ = counts;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// Since v0.1.0.
    pub async fn execute_as<T: FromRow>(&self, db: &QueryCreator) -> Result<Vec<T>> {
        self.run(db).await?.iter().map(T::from_row).collect()
    }

    async fn run(&self, db: &QueryCreator) -> Result<Vec<Row>> {
        let root = RootNode::Raw(match self.node.clone()? {
            ExpressionNode::Raw(raw) => raw,
            other => RawNode::from_fragments(vec![String::new(); 2], vec![other]),
        });
        let context = db.context();
        let query = context.compile(&None, root, QueryId::new())?;
        Ok(context.run(&query).await?.rows)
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
