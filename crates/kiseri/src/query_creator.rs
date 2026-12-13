//! Mirrors Kysely's `query-creator.ts`: the methods that start a query.

use crate::query_builder::{
    DeleteQueryBuilder, InsertQueryBuilder, QueryContext, SelectQueryBuilder, UpdateQueryBuilder,
};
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

    /// Starts a `select` query on `table`.
    ///
    /// Since v0.1.0.
    pub fn select_from(&self, table: &str) -> SelectQueryBuilder {
        SelectQueryBuilder::new(self.context.clone(), table)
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
