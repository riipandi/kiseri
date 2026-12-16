//! Mirrors Kysely's `query-builder/insert-query-builder.ts`.

use super::{InsertResult, QueryContext, execute_methods, keep, returning_methods};
use crate::operation_node::{InsertQueryNode, RootNode, WithNode};
use crate::parser::insert_values_parser::{IntoRows, parse_insert_expression};
use crate::parser::reference_parser::{IntoNames, parse_column_name};
use crate::parser::table_parser::parse_table;
use crate::query_id::QueryId;
use crate::{CompiledQuery, Error, Expression, Result};

/// Builds an `insert` query.
///
/// ```
/// use kiseri::{Kiseri, Value};
/// use kiseri_postgres::PostgresDialect;
///
/// let db = Kiseri::new(PostgresDialect::compile_only());
/// let query = db
///     .insert_into("wizard")
///     .values([("first_name", "Hermione".into()), ("last_name", "Granger".into())])
///     .returning("id")
///     .compile()?;
/// assert_eq!(
///     query.sql,
///     r#"insert into "wizard" ("first_name", "last_name") values ($1, $2) returning "id""#
/// );
/// assert_eq!(query.parameters, [Value::from("Hermione"), Value::from("Granger")]);
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct InsertQueryBuilder {
    context: QueryContext,
    node: InsertQueryNode,
    error: Option<Error>,
    query_id: QueryId,
}

impl InsertQueryBuilder {
    pub(crate) fn new(context: QueryContext, table: &str) -> Self {
        let (into, error) = match parse_table(table) {
            Ok(table) => (Some(table), None),
            Err(error) => (None, Some(error)),
        };
        Self {
            context,
            node: InsertQueryNode {
                with: None,
                into,
                columns: Vec::new(),
                values: None,
                expression: None,
                returning: None,
                default_values: false,
            },
            error,
            query_id: QueryId::new(),
        }
    }

    /// Starts the query with the `with` clause its creator carries.
    pub(crate) fn with_clause(mut self, with: Option<WithNode>, error: Option<Error>) -> Self {
        self.node.with = with;
        // The clause comes first in the SQL, so its error comes first too.
        self.error = error.or(self.error);
        self
    }

    /// Sets the columns that the values fill, as `insert into t (a, b)`.
    ///
    /// [`values`](Self::values) sets the columns too and replaces these.
    ///
    /// Since v0.1.0.
    pub fn columns(mut self, columns: impl IntoNames) -> Self {
        self.node.columns = columns
            .into_names()
            .iter()
            .map(|name| parse_column_name(name))
            .collect();
        self
    }

    /// Sets the rows to insert: one row, or several, each a list of `(column, value)` pairs.
    ///
    /// The columns are those named in any row, in order of first appearance, and a row that leaves
    /// one out writes `default` for it.
    ///
    /// ```
    /// # use kiseri::Kiseri;
    /// # use kiseri_postgres::PostgresDialect;
    /// # let db = Kiseri::new(PostgresDialect::compile_only());
    /// let query = db
    ///     .insert_into("wizard")
    ///     .values(vec![
    ///         vec![("first_name", "Harry".into()), ("house_id", 1.into())],
    ///         vec![("first_name", "Draco".into())],
    ///     ])
    ///     .compile()?;
    /// assert_eq!(
    ///     query.sql,
    ///     r#"insert into "wizard" ("first_name", "house_id") values ($1, $2), ($3, default)"#
    /// );
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    pub fn values(mut self, rows: impl IntoRows) -> Self {
        let (columns, values) = parse_insert_expression(rows.into_rows());
        self.node.columns = columns;
        self.node.values = Some(values);
        self.node.expression = None;
        self
    }

    /// Inserts the rows of a query, as `insert into t (a, b) select ..`; name the columns with
    /// [`columns`](Self::columns). The operand is a subquery, or any
    /// [`Expression`](crate::Expression). It replaces the rows of [`values`](Self::values), and
    /// `values` replaces it.
    ///
    /// ```
    /// # use kiseri::Kiseri;
    /// # use kiseri_postgres::PostgresDialect;
    /// # let db = Kiseri::new(PostgresDialect::compile_only());
    /// let query = db
    ///     .insert_into("wizard")
    ///     .columns(["first_name", "last_name"])
    ///     .expression(db.select_from("alumnus").select(["first_name", "last_name"]).and_where("year", "<", 1990))
    ///     .compile()?;
    /// assert_eq!(
    ///     query.sql,
    ///     r#"insert into "wizard" ("first_name", "last_name") select "first_name", "last_name" from "alumnus" where "year" < $1"#
    /// );
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    pub fn expression(mut self, query: impl Into<Expression>) -> Self {
        if let Some(expression) = keep(&mut self.error, query.into().into_node()) {
            self.node.expression = Some(expression);
            self.node.values = None;
        }
        self
    }

    /// Makes the query `insert into t default values`.
    ///
    /// Since v0.1.0.
    pub fn default_values(mut self) -> Self {
        self.node.default_values = true;
        self
    }

    /// Compiles the query to SQL text and parameters, or returns the first input error.
    ///
    /// Since v0.1.0.
    pub fn compile(&self) -> Result<CompiledQuery> {
        let root = RootNode::Insert(Box::new(self.node.clone()));
        self.context.compile(&self.error, root, self.query_id)
    }
}

returning_methods!(InsertQueryBuilder);

impl InsertQueryBuilder {
    /// Runs the query and returns its summary: the id of the last inserted row (SQLite) and the
    /// number of rows inserted. Rows from a `returning` clause are dropped; use `execute` for
    /// them.
    ///
    /// Since v0.1.0.
    pub async fn execute_result(&self) -> Result<InsertResult> {
        let result = self.run().await?;
        Ok(InsertResult {
            insert_id: result.insert_id,
            num_inserted_or_updated_rows: result.num_affected_rows,
        })
    }
}

execute_methods!(InsertQueryBuilder);
