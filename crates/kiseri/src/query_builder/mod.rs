//! The query builders, as in Kysely's `query-builder/` folder.
//!
//! Every method takes the builder by value and returns it. A builder parses its input as it is
//! given and keeps the first error until `compile()` returns it.

mod delete_query_builder;
mod insert_query_builder;
mod select_query_builder;
mod update_query_builder;

use std::sync::Arc;

pub use delete_query_builder::DeleteQueryBuilder;
pub use insert_query_builder::InsertQueryBuilder;
pub use select_query_builder::SelectQueryBuilder;
pub use update_query_builder::UpdateQueryBuilder;

use crate::dialect::DialectAdapter;
use crate::operation_node::RootNode;
use crate::query_compiler::{CompiledQuery, QueryCompiler};
use crate::query_id::QueryId;
use crate::{Error, Result};

/// What a [`Kiseri`](crate::Kiseri) instance hands to each builder it starts: the shared compiler
/// and adapter, as Kysely's builders reach them through their executor.
#[derive(Clone)]
pub(crate) struct QueryContext {
    pub(crate) compiler: Arc<dyn QueryCompiler>,
    // Builders read it once they check `returning` support.
    #[allow(dead_code)]
    pub(crate) adapter: Arc<dyn DialectAdapter>,
}

impl QueryContext {
    /// Returns the stored input error, or compiles `root`.
    pub(crate) fn compile(&self, error: &Option<Error>, root: RootNode, query_id: QueryId) -> Result<CompiledQuery> {
        match error {
            Some(error) => Err(error.clone()),
            None => self.compiler.compile_query(&root, query_id),
        }
    }
}
