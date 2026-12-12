//! Mirrors Kysely's `query-compiler/compiled-query.ts`.

use crate::operation_node::RootNode;
use crate::query_id::QueryId;
use crate::value::Value;

/// SQL text with its bound parameters, ready for a driver.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct CompiledQuery {
    /// The SQL text, with the dialect's placeholders.
    pub sql: String,
    /// The values for the placeholders, in order.
    pub parameters: Vec<Value>,
    /// The tree the SQL came from, kept so a driver or plugin can inspect it.
    pub query: RootNode,
    /// The id of the query that produced this.
    pub query_id: QueryId,
}
