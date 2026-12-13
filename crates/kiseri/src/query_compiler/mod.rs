//! Compiling a query tree to SQL, as in Kysely's `query-compiler/` folder.
//!
//! Since v0.1.0.

mod compiled_query;
mod default_query_compiler;

pub use compiled_query::CompiledQuery;
pub use default_query_compiler::DefaultQueryCompiler;

use crate::Result;
use crate::operation_node::RootNode;
use crate::query_id::QueryId;

/// Turns a query tree into SQL text and parameters (Kysely's `QueryCompiler`).
///
/// Implementations hold no per-query state, so one compiler serves every query of a `Kiseri`
/// instance from any thread. The trait is object-safe: the instance holds a `dyn QueryCompiler`
/// picked by its dialect.
///
/// Since v0.1.0.
pub trait QueryCompiler: Send + Sync {
    /// Compiles `node` and returns the SQL, the parameters in placeholder order, and the tree it
    /// came from.
    ///
    /// Returns an error for a tree that has no valid SQL: a `select` with no selection, an
    /// `insert` with neither rows nor `default values`, an `update` with no column updates, or an
    /// immediate value that cannot be written into SQL.
    fn compile_query(&self, node: &RootNode, query_id: QueryId) -> Result<CompiledQuery>;
}

#[cfg(test)]
mod ddl_tests;
#[cfg(test)]
mod tests;
