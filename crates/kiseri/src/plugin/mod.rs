//! Plugins rewrite a query before it compiles and its result after it runs, as in Kysely's
//! `plugin/` folder.
//!
//! A plugin is registered on a [`Kiseri`](crate::Kiseri) with `with_plugin`; every query started
//! from that instance (and from its transactions) goes through the plugins in registration order,
//! on the way in and on the way out. Four plugins ship here: [`WithSchema`], [`CamelCase`],
//! [`DeduplicateJoins`], and, with the `json` feature, [`ParseJsonResults`].
//!
//! Since v0.1.0.

mod camel_case;
mod deduplicate_joins;
#[cfg(feature = "json")]
mod parse_json_results;
mod with_schema;

use std::sync::Arc;

pub use camel_case::CamelCase;
pub use deduplicate_joins::DeduplicateJoins;
#[cfg(feature = "json")]
pub use parse_json_results::ParseJsonResults;
pub use with_schema::WithSchema;

use crate::driver::QueryResult;
use crate::operation_node::RootNode;
use crate::query_builder::QueryContext;
use crate::query_id::QueryId;

/// Rewrites the query tree before the compiler sees it and the rows after the driver returns
/// them (Kysely's `KyselyPlugin`).
///
/// Both methods default to returning their input, so a plugin implements the half it needs. A
/// plugin is shared by every query of the instance and its clones, from any thread, so it holds
/// no per-query state; the built-in plugins build a fresh transformer for each query.
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri::operation_node::RootNode;
/// use kiseri::plugin::Plugin;
/// use kiseri::QueryId;
/// use kiseri_sqlite::SqliteDialect;
///
/// struct Spy;
///
/// impl Plugin for Spy {
///     fn transform_query(&self, query_id: QueryId, node: RootNode) -> RootNode {
///         println!("query {query_id} is a {}", if matches!(node, RootNode::Select(_)) { "select" } else { "statement" });
///         node
///     }
/// }
///
/// let db = Kiseri::new(SqliteDialect::compile_only()).with_plugin(Spy);
/// let query = db.select_from("wizard").select_all().compile()?;
/// assert_eq!(query.sql, r#"select * from "wizard""#);
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// Since v0.1.0.
pub trait Plugin: Send + Sync {
    /// Returns the tree to compile in place of `node`. The result must be the same kind of root
    /// node as the one given (a select stays a select): the executor counts affected rows from
    /// the kind, and Kysely rejects a plugin that changes it. `query_id` is the id that
    /// [`CompiledQuery::query_id`](crate::CompiledQuery::query_id) and the `tracing` event carry.
    fn transform_query(&self, query_id: QueryId, node: RootNode) -> RootNode {
        let _ = query_id;
        node
    }

    /// Returns the result to hand to the caller in place of `result`. A streamed query calls it
    /// once for each chunk.
    fn transform_result(&self, query_id: QueryId, result: QueryResult) -> QueryResult {
        let _ = query_id;
        result
    }
}

/// The plugins of one instance, in registration order.
pub(crate) type Plugins = Arc<[Arc<dyn Plugin>]>;

impl QueryContext {
    /// Runs `transform_query` of each plugin in registration order.
    pub(crate) fn transform_query(&self, node: RootNode, query_id: QueryId) -> RootNode {
        self.plugins
            .iter()
            .fold(node, |node, plugin| plugin.transform_query(query_id, node))
    }

    /// Runs `transform_result` of each plugin in registration order.
    pub(crate) fn transform_result(&self, query_id: QueryId, result: QueryResult) -> QueryResult {
        self.plugins
            .iter()
            .fold(result, |result, plugin| plugin.transform_result(query_id, result))
    }

    /// The same context with no plugin, for what the library runs for itself: the migrator's own
    /// table and a database's catalog queries.
    pub(crate) fn without_plugins(&self) -> QueryContext {
        QueryContext {
            plugins: Arc::from(Vec::new()),
            ..self.clone()
        }
    }
}
