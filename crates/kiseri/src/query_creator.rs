//! Mirrors Kysely's `query-creator.ts`: the methods that start a query.

use crate::operation_node::{CommonTableExpressionNode, WithNode};
use crate::parser::table_parser::IntoTable;
use crate::parser::with_parser::parse_common_table_expression_name;
use crate::query_builder::{
    DeleteQueryBuilder, FunctionModule, InsertQueryBuilder, MergeQueryBuilder, QueryContext, SelectQueryBuilder,
    UpdateQueryBuilder,
};
use crate::{AliasedExpression, Error, ExpressionBuilder};
use crate::{IntoWriteTable, IntoWriteTables};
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
    with: Option<WithNode>,
    error: Option<Error>,
}

impl QueryCreator {
    pub(crate) fn new(context: QueryContext) -> Self {
        Self {
            context,
            with: None,
            error: None,
        }
    }

    /// Adds a common table expression, `with "name" as (query)`, to the queries this creator
    /// starts: `select_from`, `select_no_from`, `insert_into`, `update_table`, and `delete_from`.
    /// `name` is the table name, optionally followed by its columns in parentheses
    /// (`"ancestors(name, parent)"`); a malformed one is returned by `compile()`. The query is a
    /// select; call `with` again for another expression, which can read the ones before it.
    ///
    /// ```
    /// # use kiseri::Kiseri;
    /// # use kiseri_postgres::PostgresDialect;
    /// # let db = Kiseri::new(PostgresDialect::compile_only());
    /// let query = db
    ///     .with(
    ///         "gryffindor",
    ///         db.select_from("wizard").select(["id", "first_name"]).and_where("house_id", "=", 1),
    ///     )
    ///     .select_from("gryffindor")
    ///     .select_all()
    ///     .compile()?;
    /// assert_eq!(
    ///     query.sql,
    ///     r#"with "gryffindor" as (select "id", "first_name" from "wizard" where "house_id" = $1) select * from "gryffindor""#
    /// );
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    pub fn with(&self, name: &str, query: SelectQueryBuilder) -> QueryCreator {
        self.with_expression(name, query, None, false)
    }

    /// Adds a common table expression and makes the clause `with recursive`, so the query can
    /// read the table it defines. Any call to `with_recursive` makes the whole clause recursive,
    /// the earlier and later expressions too.
    ///
    /// ```
    /// # use kiseri::Kiseri;
    /// # use kiseri_postgres::PostgresDialect;
    /// # let db = Kiseri::new(PostgresDialect::compile_only());
    /// let query = db
    ///     .with_recursive(
    ///         "line(id, mentor_id)",
    ///         db.select_from("wizard")
    ///             .select(["id", "mentor_id"])
    ///             .and_where("first_name", "=", "Harry")
    ///             .union_all(
    ///                 db.select_from("wizard")
    ///                     .inner_join("line", "wizard.id", "line.mentor_id")
    ///                     .select(["wizard.id", "wizard.mentor_id"]),
    ///             ),
    ///     )
    ///     .select_from("line")
    ///     .select("id")
    ///     .compile()?;
    /// assert_eq!(
    ///     query.sql,
    ///     concat!(
    ///         r#"with recursive "line"("id", "mentor_id") as (select "id", "mentor_id" from "wizard" "#,
    ///         r#"where "first_name" = $1 union all select "wizard"."id", "wizard"."mentor_id" from "wizard" "#,
    ///         r#"inner join "line" on "wizard"."id" = "line"."mentor_id") select "id" from "line""#,
    ///     )
    /// );
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    pub fn with_recursive(&self, name: &str, query: SelectQueryBuilder) -> QueryCreator {
        self.with_expression(name, query, None, true)
    }

    /// Adds a common table expression written `as materialized`, which asks the database to
    /// compute it once. SQLite reads it from version 3.35.
    ///
    /// Since v0.1.0.
    pub fn with_materialized(&self, name: &str, query: SelectQueryBuilder) -> QueryCreator {
        self.with_expression(name, query, Some(true), false)
    }

    /// Adds a common table expression written `as not materialized`, which asks the database to
    /// fold it into the query that reads it.
    ///
    /// Since v0.1.0.
    pub fn with_not_materialized(&self, name: &str, query: SelectQueryBuilder) -> QueryCreator {
        self.with_expression(name, query, Some(false), false)
    }

    fn with_expression(
        &self,
        name: &str,
        query: SelectQueryBuilder,
        materialized: Option<bool>,
        recursive: bool,
    ) -> QueryCreator {
        let mut next = self.clone();
        let expression = parse_common_table_expression_name(name)
            .and_then(|name| query.into_node().map(|expression| (name, expression)));
        match expression {
            Ok((name, expression)) => {
                let with = next.with.get_or_insert(WithNode {
                    expressions: Vec::new(),
                    recursive: false,
                });
                with.recursive |= recursive;
                with.expressions.push(CommonTableExpressionNode {
                    name,
                    materialized,
                    expression,
                });
            }
            Err(error) => {
                next.error.get_or_insert(error);
            }
        }
        next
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
        SelectQueryBuilder::new(self.context.clone(), table).with_clause(self.with.clone(), self.error.clone())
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
        SelectQueryBuilder::new_no_from(self.context.clone())
            .with_clause(self.with.clone(), self.error.clone())
            .select_expr(build)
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

    /// Starts an `insert` query into `table`: a `table` or `schema.table` string, or a
    /// [`TableRef`](crate::table::TableRef) handle. An alias is not read.
    ///
    /// Since v0.1.0.
    pub fn insert_into(&self, table: impl IntoWriteTable) -> InsertQueryBuilder {
        InsertQueryBuilder::new(self.context.clone(), table).with_clause(self.with.clone(), self.error.clone())
    }

    /// Starts a `replace into` query on `table`, SQLite's `insert or replace into` in one word. It
    /// is an insert in every other way, and Postgres has no `replace`, so `compile()` fails there
    /// with [`Error::UnsupportedClause`].
    ///
    /// ```
    /// # use kiseri::Kiseri;
    /// # use kiseri_sqlite::SqliteDialect;
    /// # let db = Kiseri::new(SqliteDialect::compile_only());
    /// let query = db
    ///     .replace_into("house")
    ///     .values([("name", "Ravenclaw".into())])
    ///     .compile()?;
    /// assert_eq!(query.sql, r#"replace into "house" ("name") values (?)"#);
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    pub fn replace_into(&self, table: impl IntoWriteTable) -> InsertQueryBuilder {
        self.insert_into(table).replace()
    }

    /// Starts an `update` query on `table`: a string (which may carry an alias) or a
    /// [`TableRef`](crate::table::TableRef) handle, or an array or a `Vec` of them for MySQL and
    /// MariaDB's `update a, b set ..`. Postgres and SQLite have no such form, so `compile()` fails
    /// there with [`Error::UnsupportedClause`].
    ///
    /// ```
    /// use kiseri::{Clause, Error, Kiseri};
    /// use kiseri_postgres::PostgresDialect;
    ///
    /// let db = Kiseri::new(PostgresDialect::compile_only());
    /// let error = db
    ///     .update_table(["wizard", "house"])
    ///     .set("wizard.year", 7)
    ///     .and_where_ref("wizard.house_id", "=", "house.id")
    ///     .compile()
    ///     .unwrap_err();
    /// assert!(matches!(error, Error::UnsupportedClause { clause, .. } if clause == Clause::MultiTableUpdate.name()));
    /// ```
    ///
    /// Since v0.1.0; the list form since v0.5.0.
    pub fn update_table(&self, table: impl IntoWriteTables) -> UpdateQueryBuilder {
        UpdateQueryBuilder::new(self.context.clone(), table).with_clause(self.with.clone(), self.error.clone())
    }

    /// Starts a `delete` query on `table`: a string (which may carry an alias) or a
    /// [`TableRef`](crate::table::TableRef) handle, or an array or a `Vec` of them for MySQL and
    /// MariaDB's `delete from a, b using ..`. Postgres and SQLite have no such form, so `compile()`
    /// fails there with [`Error::UnsupportedClause`].
    ///
    /// ```
    /// use kiseri::{Clause, Error, Kiseri};
    /// use kiseri_postgres::PostgresDialect;
    ///
    /// let db = Kiseri::new(PostgresDialect::compile_only());
    /// let error = db
    ///     .delete_from(["wizard", "house"])
    ///     .using("wizard")
    ///     .inner_join("house", "house.id", "wizard.house_id")
    ///     .compile()
    ///     .unwrap_err();
    /// assert!(matches!(error, Error::UnsupportedClause { clause, .. } if clause == Clause::MultiTableDelete.name()));
    /// ```
    ///
    /// Since v0.1.0; the list form since v0.5.0.
    pub fn delete_from(&self, table: impl IntoWriteTables) -> DeleteQueryBuilder {
        DeleteQueryBuilder::new(self.context.clone(), table).with_clause(self.with.clone(), self.error.clone())
    }

    /// Starts a `merge into` query on `table`, a string that may carry an alias or a
    /// [`TableRef`](crate::table::TableRef) handle. Postgres only: on SQLite
    /// `compile()` returns [`Error::UnsupportedClause`]. See [`MergeQueryBuilder`].
    ///
    /// Since v0.1.0.
    pub fn merge_into(&self, table: impl IntoWriteTable) -> MergeQueryBuilder {
        MergeQueryBuilder::new(self.context.clone(), table).with_clause(self.with.clone(), self.error.clone())
    }

    /// Starts a schema statement: `create_table`, `alter_table`, `drop_table`, `create_index`, or
    /// `drop_index`. Inside a transaction, `trx.schema()` runs on its connection.
    ///
    /// Since v0.1.0.
    pub fn schema(&self) -> SchemaModule {
        SchemaModule::new(self.context.clone())
    }

    /// Reads the database's schemas, tables, and columns. Inside a transaction,
    /// `trx.introspection()` reads on its connection. Plugins do not apply to what it reads, as in
    /// Kysely: a `WithSchema` or `CamelCase` plugin would otherwise change the catalog queries.
    ///
    /// Since v0.1.0.
    pub fn introspection(&self) -> Introspection {
        Introspection::new(
            Arc::clone(&self.context.introspector),
            QueryCreator::new(self.context.without_plugins()),
        )
    }

    pub(crate) fn context(&self) -> &QueryContext {
        &self.context
    }
}
