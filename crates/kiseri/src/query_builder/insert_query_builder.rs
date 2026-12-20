//! Mirrors Kysely's `query-builder/insert-query-builder.ts`.

use super::{InsertResult, OnConflictBuilder, QueryContext, execute_methods, explain_methods, keep, returning_methods};
use crate::IntoWriteTable;
use crate::operation_node::{InsertQueryNode, OnDuplicateKeyNode, OrAction, OrActionNode, RootNode, WithNode};
use crate::parser::insert_values_parser::{IntoRows, parse_insert_expression};
use crate::parser::reference_parser::{IntoNames, IntoReference, parse_column_name};
use crate::parser::update_set_parser::{parse_expression_update, parse_update};
use crate::query_id::QueryId;
use crate::table::OperandFor;
use crate::{CompiledQuery, Error, Expression, ExpressionBuilder, Result};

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
    pub(crate) fn new(context: QueryContext, table: impl IntoWriteTable) -> Self {
        let (into, error) = match table.into_plain_table() {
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
                on_conflict: None,
                on_duplicate_key: None,
                or_action: None,
                ignore: false,
                replace: false,
                returning: None,
                default_values: false,
                end_modifiers: Vec::new(),
                explain: None,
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
            .into_bare_names()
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

    /// Adds the `on conflict` clause the closure builds from an [`OnConflictBuilder`]. A second call
    /// replaces the first.
    ///
    /// ```
    /// # use kiseri::Kiseri;
    /// # use kiseri_postgres::PostgresDialect;
    /// # let db = Kiseri::new(PostgresDialect::compile_only());
    /// let query = db
    ///     .insert_into("spell")
    ///     .values([("name", "Lumos".into())])
    ///     .on_conflict(|oc| oc.column("name").do_nothing())
    ///     .compile()?;
    /// assert_eq!(
    ///     query.sql,
    ///     r#"insert into "spell" ("name") values ($1) on conflict ("name") do nothing"#
    /// );
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    pub fn on_conflict(mut self, build: impl FnOnce(OnConflictBuilder) -> OnConflictBuilder) -> Self {
        let clause = build(OnConflictBuilder::new(self.context.clone())).into_node();
        if let Some(clause) = keep(&mut self.error, clause) {
            self.node.on_conflict = Some(clause);
        }
        self
    }

    /// Makes the query `insert or abort into`: a conflict aborts the statement and keeps its
    /// earlier changes. Postgres has no `insert or`, so `compile()` fails there with
    /// [`Error::UnsupportedClause`]; the same holds for the four methods below. A later `or_*`
    /// call replaces an earlier one.
    ///
    /// Since v0.1.0.
    pub fn or_abort(self) -> Self {
        self.or_action(OrAction::Abort)
    }

    /// Makes the query `insert or fail into`: a conflict fails the statement and keeps the rows it
    /// already changed. See [`or_abort`](Self::or_abort).
    ///
    /// Since v0.1.0.
    pub fn or_fail(self) -> Self {
        self.or_action(OrAction::Fail)
    }

    /// Makes the query `insert or ignore into`: a conflicting row is skipped. See
    /// [`or_abort`](Self::or_abort).
    ///
    /// Since v0.1.0.
    pub fn or_ignore(self) -> Self {
        self.or_action(OrAction::Ignore)
    }

    /// Makes the query `insert or replace into`: a conflicting row is deleted and the new one
    /// inserted. See [`or_abort`](Self::or_abort).
    ///
    /// Since v0.1.0.
    pub fn or_replace(self) -> Self {
        self.or_action(OrAction::Replace)
    }

    /// Makes the query `insert or rollback into`: a conflict rolls back the transaction. See
    /// [`or_abort`](Self::or_abort).
    ///
    /// Since v0.1.0.
    pub fn or_rollback(self) -> Self {
        self.or_action(OrAction::Rollback)
    }

    /// Makes the query `insert ignore into` (MySQL and MariaDB): a row that would break a unique
    /// key or a primary key is skipped, and the statement reports no error for it. SQLite spells
    /// this [`or_ignore`](Self::or_ignore), and Postgres uses `on conflict do nothing`, so
    /// `compile()` fails on both with [`Error::UnsupportedClause`].
    ///
    /// ```
    /// use kiseri::{Clause, Error, Kiseri};
    /// use kiseri_postgres::PostgresDialect;
    ///
    /// let db = Kiseri::new(PostgresDialect::compile_only());
    /// let error = db
    ///     .insert_into("spell")
    ///     .ignore()
    ///     .values([("name", "Lumos".into())])
    ///     .compile()
    ///     .unwrap_err();
    /// assert!(matches!(error, Error::UnsupportedClause { clause, .. } if clause == Clause::InsertIgnore.name()));
    /// ```
    ///
    /// Since v0.3.0.
    pub fn ignore(mut self) -> Self {
        self.node.ignore = true;
        self
    }

    /// Adds the assignment `column = value` to `on duplicate key update` (MySQL and MariaDB): when
    /// a row breaks a unique key or a primary key, the row that exists is updated in place of the
    /// insert. `value` is read as in [`UpdateQueryBuilder::set`](super::UpdateQueryBuilder::set).
    /// A call after the first adds another assignment. Postgres and SQLite use
    /// [`on_conflict`](Self::on_conflict), so `compile()` fails on both with
    /// [`Error::UnsupportedClause`].
    ///
    /// ```
    /// use kiseri::{Clause, Error, Kiseri};
    /// use kiseri_postgres::PostgresDialect;
    ///
    /// let db = Kiseri::new(PostgresDialect::compile_only());
    /// let error = db
    ///     .insert_into("spell")
    ///     .values([("name", "Lumos".into())])
    ///     .on_duplicate_key_update("incantation", "Lumos Maxima")
    ///     .compile()
    ///     .unwrap_err();
    /// assert!(matches!(error, Error::UnsupportedClause { clause, .. } if clause == Clause::OnDuplicateKeyUpdate.name()));
    /// ```
    ///
    /// Since v0.3.0.
    pub fn on_duplicate_key_update<C: IntoReference>(mut self, column: C, value: impl OperandFor<C::Operand>) -> Self {
        if let Some(update) = keep(&mut self.error, parse_update(column, value)) {
            self.push_duplicate_key_update(update);
        }
        self
    }

    /// Adds the assignment `column = <expression>` to `on duplicate key update`, with the
    /// expression built by the closure, as [`set_expr`](super::UpdateQueryBuilder::set_expr)
    /// takes it. See [`on_duplicate_key_update`](Self::on_duplicate_key_update).
    ///
    /// Since v0.3.0.
    pub fn on_duplicate_key_update_expr(
        mut self,
        column: impl IntoReference,
        build: impl FnOnce(&ExpressionBuilder) -> Expression,
    ) -> Self {
        let value = build(&ExpressionBuilder::new(self.context.clone()));
        if let Some(update) = keep(&mut self.error, parse_expression_update(column, value)) {
            self.push_duplicate_key_update(update);
        }
        self
    }

    fn push_duplicate_key_update(&mut self, update: crate::operation_node::ColumnUpdateNode) {
        self.node
            .on_duplicate_key
            .get_or_insert_with(|| OnDuplicateKeyNode { updates: Vec::new() })
            .updates
            .push(update);
    }

    fn or_action(mut self, action: OrAction) -> Self {
        self.node.or_action = Some(OrActionNode { action });
        self
    }

    /// Starts the statement as `replace into` instead of `insert into`.
    pub(crate) fn replace(mut self) -> Self {
        self.node.replace = true;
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
explain_methods!(InsertQueryBuilder, end_modifiers);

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
