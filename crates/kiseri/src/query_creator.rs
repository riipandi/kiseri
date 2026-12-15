//! Mirrors Kysely's `query-creator.ts`: the methods that start a query.

use crate::parser::table_parser::IntoTable;
use crate::query_builder::{
    DeleteQueryBuilder, FunctionModule, InsertQueryBuilder, QueryContext, SelectQueryBuilder, UpdateQueryBuilder,
};
use crate::{AliasedExpression, ExpressionBuilder};
use std::sync::Arc;

use crate::introspection::Introspection;
use crate::schema::SchemaModule;

/// Starts queries; [`Kiseri`](crate::Kiseri) dereferences to it.
///
/// A `table` argument is `table`, `schema.table`, or either followed by ` as alias` (`insert_into`
/// takes no alias). A malformed one is returned by `compile()` of the builder.
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct QueryCreator {
    context: QueryContext,
}

impl QueryCreator {
    pub(crate) fn new(context: QueryContext) -> Self {
        Self { context }
    }

    /// Starts a `select` query on `table`: a name, or a subquery with its alias.
    ///
    /// ```
    /// # use kiseri::Kiseri;
    /// # use kiseri_sqlite::SqliteDialect;
    /// # let db = Kiseri::new(SqliteDialect::compile_only());
    /// let query = db
    ///     .select_from(db.select_from("spell").select(["wizard_id", "name"]).as_("s"))
    ///     .select_all()
    ///     .compile()?;
    /// assert_eq!(query.sql, r#"select * from (select "wizard_id", "name" from "spell") as "s""#);
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    pub fn select_from(&self, table: impl IntoTable) -> SelectQueryBuilder {
        SelectQueryBuilder::new(self.context.clone(), table)
    }

    /// Starts a `select` query with no `from` clause, selecting the aliased expressions the
    /// closure returns, as [`select_expr`](SelectQueryBuilder::select_expr) does.
    ///
    /// ```
    /// # use kiseri::Kiseri;
    /// # use kiseri_sqlite::SqliteDialect;
    /// # let db = Kiseri::new(SqliteDialect::compile_only());
    /// let query = db
    ///     .select_no_from(|eb| {
    ///         [eb.select_from("wizard")
    ///             .select("first_name")
    ///             .order_by("first_name")
    ///             .limit(1)
    ///             .as_("first_wizard")]
    ///     })
    ///     .compile()?;
    /// assert_eq!(
    ///     query.sql,
    ///     r#"select (select "first_name" from "wizard" order by "first_name" limit ?) as "first_wizard""#
    /// );
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    pub fn select_no_from<I>(&self, build: impl FnOnce(&ExpressionBuilder) -> I) -> SelectQueryBuilder
    where
        I: IntoIterator<Item = AliasedExpression>,
    {
        SelectQueryBuilder::new_no_from(self.context.clone()).select_expr(build)
    }

    /// Starts a function call outside an expression closure, as Kysely's `db.fn`: a sort key such
    /// as `order_by((db.fn_().count_all(), "desc"))`. The same module is
    /// [`ExpressionBuilder::fn_`](ExpressionBuilder::fn_).
    ///
    /// ```
    /// # use kiseri::Kiseri;
    /// # use kiseri_sqlite::SqliteDialect;
    /// # let db = Kiseri::new(SqliteDialect::compile_only());
    /// let query = db
    ///     .select_from("wizard")
    ///     .select("house_id")
    ///     .group_by("house_id")
    ///     .order_by((db.fn_().count_all(), "desc"))
    ///     .compile()?;
    /// assert_eq!(
    ///     query.sql,
    ///     r#"select "house_id" from "wizard" group by "house_id" order by count(*) desc"#
    /// );
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    pub fn fn_(&self) -> FunctionModule {
        FunctionModule::new(self.context.clone())
    }

    /// Starts an `insert` query into `table`.
    ///
    /// Since v0.1.0.
    pub fn insert_into(&self, table: &str) -> InsertQueryBuilder {
        InsertQueryBuilder::new(self.context.clone(), table)
    }

    /// Starts an `update` query on `table`.
    ///
    /// Since v0.1.0.
    pub fn update_table(&self, table: &str) -> UpdateQueryBuilder {
        UpdateQueryBuilder::new(self.context.clone(), table)
    }

    /// Starts a `delete` query on `table`.
    ///
    /// Since v0.1.0.
    pub fn delete_from(&self, table: &str) -> DeleteQueryBuilder {
        DeleteQueryBuilder::new(self.context.clone(), table)
    }

    /// Starts a schema statement: `create_table`, `alter_table`, `drop_table`, `create_index`, or
    /// `drop_index`. Inside a transaction, `trx.schema()` runs on its connection.
    ///
    /// Since v0.1.0.
    pub fn schema(&self) -> SchemaModule {
        SchemaModule::new(self.context.clone())
    }

    /// Reads the database's schemas, tables, and columns. Inside a transaction,
    /// `trx.introspection()` reads on its connection.
    ///
    /// Since v0.1.0.
    pub fn introspection(&self) -> Introspection {
        Introspection::new(Arc::clone(&self.context.introspector), self.clone())
    }

    pub(crate) fn context(&self) -> &QueryContext {
        &self.context
    }
}
