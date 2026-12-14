//! Mirrors Kysely's `dialect/database-introspector.ts`: what a database says about its own tables
//! and columns. Each dialect has an introspector (in its driver crate);
//! [`QueryCreator::introspection`] hands it the connection.
//!
//! Since v0.1.0.

use std::sync::Arc;

use crate::driver::BoxFuture;
use crate::operation_node::{RawNode, RootNode};
use crate::query_compiler::CompiledQuery;
use crate::query_creator::QueryCreator;
use crate::query_id::QueryId;
use crate::sql::AssertSqlSafe;
use crate::{Result, Row, Value};

/// Reads a database's schemas, tables, and columns through a [`QueryCreator`].
///
/// A dialect implements it with the catalog queries of its database. `QueryCreator::introspection`
/// binds it to a creator, so `db.introspection().get_tables().await` and
/// `trx.introspection().get_tables().await` read through the instance or the transaction.
///
/// Since v0.1.0.
pub trait DatabaseIntrospector: Send + Sync {
    /// The schemas of the database; none for SQLite, which has no schemas.
    fn get_schemas<'a>(&'a self, db: &'a QueryCreator) -> BoxFuture<'a, Result<Vec<SchemaMetadata>>>;

    /// The tables and views, with their columns.
    fn get_tables<'a>(
        &'a self,
        db: &'a QueryCreator,
        options: DatabaseMetadataOptions,
    ) -> BoxFuture<'a, Result<Vec<TableMetadata>>>;
}

/// What `get_tables` includes.
///
/// Since v0.1.0.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DatabaseMetadataOptions {
    /// Include the table the migrator keeps, which is left out by default.
    pub with_internal_tables: bool,
    /// The name of the migrator's table, as `table` or `schema.table` (what `Migrator::table`
    /// takes), when it is not `kiseri_migration`. `None` leaves out `kiseri_migration`; `Some`
    /// leaves out that table instead, so a table that happens to be called `kiseri_migration`
    /// shows. A bare name matches in every schema; a qualified one only in its schema. SQLite has
    /// no schemas: `main.name` leaves out `name`, and another schema leaves out nothing, since
    /// only the `main` database is read. `with_internal_tables` lists every table either way.
    pub migration_table: Option<String>,
}

/// A schema.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchemaMetadata {
    /// The schema name.
    pub name: String,
}

/// A table or view.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableMetadata {
    /// The table name.
    pub name: String,
    /// The schema, on a database that has them.
    pub schema: Option<String>,
    /// Whether it is a view.
    pub is_view: bool,
    /// Whether it is a foreign table (Postgres).
    pub is_foreign: bool,
    /// The columns, in table order.
    pub columns: Vec<ColumnMetadata>,
}

/// A column.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColumnMetadata {
    /// The column name.
    pub name: String,
    /// The data type as the database names it: `int4` on Postgres, the declared text on SQLite.
    pub data_type: String,
    /// The schema of the data type, on a database that has them.
    pub data_type_schema: Option<String>,
    /// Whether the column fills itself in on insert: a serial or identity column on Postgres, an
    /// `autoincrement` or `integer primary key` column on SQLite.
    pub is_auto_incrementing: bool,
    /// Whether the column accepts null.
    pub is_nullable: bool,
    /// Whether the column has a default expression. An identity column has none; the sequence
    /// fills it.
    pub has_default_value: bool,
    /// The comment on the column, on a database that has them.
    pub comment: Option<String>,
}

/// An introspector bound to a [`QueryCreator`]: [`QueryCreator::introspection`] returns it.
///
/// ```no_run
/// # use kiseri::Kiseri;
/// # async fn run(db: Kiseri) -> kiseri::Result<()> {
/// for table in db.introspection().get_tables().await? {
///     println!("{} has {} columns", table.name, table.columns.len());
/// }
/// # Ok(())
/// # }
/// ```
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct Introspection {
    introspector: Arc<dyn DatabaseIntrospector>,
    db: QueryCreator,
}

impl Introspection {
    pub(crate) fn new(introspector: Arc<dyn DatabaseIntrospector>, db: QueryCreator) -> Self {
        Self { introspector, db }
    }

    /// The schemas of the database; none for SQLite.
    ///
    /// Returns [`Error::NoDriver`](crate::Error::NoDriver) when the dialect is `compile_only()`.
    ///
    /// Since v0.1.0.
    pub async fn get_schemas(&self) -> Result<Vec<SchemaMetadata>> {
        self.introspector.get_schemas(&self.db).await
    }

    /// The tables and views with their columns, without the migrator's own table.
    ///
    /// Since v0.1.0.
    pub async fn get_tables(&self) -> Result<Vec<TableMetadata>> {
        self.get_tables_with(DatabaseMetadataOptions::default()).await
    }

    /// The tables and views with their columns, as `options` says.
    ///
    /// Since v0.1.0.
    pub async fn get_tables_with(&self, options: DatabaseMetadataOptions) -> Result<Vec<TableMetadata>> {
        self.introspector.get_tables(&self.db, options).await
    }
}

/// Runs a fixed statement of a dialect: an introspector's catalog query or an adapter's lock
/// statement. The text is compiled into the dialect crate (a `&'static str` marked with
/// [`AssertSqlSafe`]), so it holds no input, and every value in it is bound from `parameters` with
/// the dialect's placeholders.
///
/// Returns [`Error::NoDriver`](crate::Error::NoDriver) when the dialect is `compile_only()`.
///
/// Since v0.1.0.
pub async fn query(db: &QueryCreator, sql: AssertSqlSafe<&'static str>, parameters: Vec<Value>) -> Result<Vec<Row>> {
    let text = sql.0;
    let query = CompiledQuery {
        sql: text.to_owned(),
        parameters,
        query: RootNode::Raw(RawNode::new(AssertSqlSafe(text.to_owned()), Vec::new())),
        query_id: QueryId::new(),
    };
    Ok(db.context().execute(&query).await?.rows)
}
