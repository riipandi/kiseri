//! Mirrors Kysely's `schema/schema-module.ts`, for the statements SQLite and Postgres run.

use super::{AlterTableBuilder, CreateIndexBuilder, CreateTableBuilder, DropIndexBuilder, DropTableBuilder};
use crate::query_builder::QueryContext;

/// Starts schema statements; [`QueryCreator::schema`](crate::QueryCreator::schema) returns it.
///
/// A table argument is `table` or `schema.table`; a malformed one is returned by `compile()` of
/// the builder.
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri::dialect::postgres::PostgresDialect;
///
/// let db = Kiseri::new(PostgresDialect::compile_only());
/// let query = db
///     .schema()
///     .create_table("wizard")
///     .add_column_with("id", "serial", |column| column.primary_key())
///     .add_column_with("first_name", "varchar(255)", |column| column.not_null())
///     .compile()?;
/// assert_eq!(
///     query.sql,
///     r#"create table "wizard" ("id" serial primary key, "first_name" varchar(255) not null)"#
/// );
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct SchemaModule {
    context: QueryContext,
}

impl SchemaModule {
    pub(crate) fn new(context: QueryContext) -> Self {
        Self { context }
    }

    /// Starts a `create table` statement.
    ///
    /// Since v0.1.0.
    pub fn create_table(&self, table: &str) -> CreateTableBuilder {
        CreateTableBuilder::new(self.context.clone(), table)
    }

    /// Starts a `drop table` statement.
    ///
    /// Since v0.1.0.
    pub fn drop_table(&self, table: &str) -> DropTableBuilder {
        DropTableBuilder::new(self.context.clone(), table)
    }

    /// Starts a `create index` statement for the index called `index_name`.
    ///
    /// Since v0.1.0.
    pub fn create_index(&self, index_name: &str) -> CreateIndexBuilder {
        CreateIndexBuilder::new(self.context.clone(), index_name)
    }

    /// Starts a `drop index` statement for the index called `index_name`.
    ///
    /// Since v0.1.0.
    pub fn drop_index(&self, index_name: &str) -> DropIndexBuilder {
        DropIndexBuilder::new(self.context.clone(), index_name)
    }

    /// Starts an `alter table` statement.
    ///
    /// Since v0.1.0.
    pub fn alter_table(&self, table: &str) -> AlterTableBuilder {
        AlterTableBuilder::new(self.context.clone(), table)
    }
}
