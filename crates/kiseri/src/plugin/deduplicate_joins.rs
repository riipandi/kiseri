//! Mirrors Kysely's `plugin/deduplicate-joins/`.

use super::Plugin;
use crate::operation_node::{
    DeleteQueryNode, JoinNode, OperationNodeTransformer, RootNode, SelectQueryNode, UpdateQueryNode,
    delete_query_children, select_query_children, update_query_children,
};
use crate::query_id::QueryId;

/// Drops a join that repeats an earlier join of the same query, as Kysely's
/// `DeduplicateJoinsPlugin` does for a select, an update, and a delete.
///
/// Two joins are the same when their trees are equal: the same type, table, alias, and condition
/// with the same bound values. It lets code that adds the joins it needs, one helper at a time,
/// leave the duplicates to the plugin.
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri::plugin::DeduplicateJoins;
/// use kiseri_postgres::PostgresDialect;
///
/// let db = Kiseri::new(PostgresDialect::compile_only()).with_plugin(DeduplicateJoins::new());
/// let query = db
///     .select_from("wizard")
///     .inner_join("house", "house.id", "wizard.house_id")
///     .inner_join("house", "house.id", "wizard.house_id")
///     .select_all()
///     .compile()?;
/// assert_eq!(
///     query.sql,
///     r#"select * from "wizard" inner join "house" on "house"."id" = "wizard"."house_id""#
/// );
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, Default)]
pub struct DeduplicateJoins;

impl DeduplicateJoins {
    /// Creates the plugin.
    ///
    /// Since v0.1.0.
    pub fn new() -> Self {
        Self
    }
}

impl Plugin for DeduplicateJoins {
    fn transform_query(&self, _query_id: QueryId, node: RootNode) -> RootNode {
        Deduplicate.transform_root(node)
    }
}

struct Deduplicate;

fn deduplicate(joins: Vec<JoinNode>) -> Vec<JoinNode> {
    let mut kept: Vec<JoinNode> = Vec::with_capacity(joins.len());
    for join in joins {
        if !kept.contains(&join) {
            kept.push(join);
        }
    }
    kept
}

impl OperationNodeTransformer for Deduplicate {
    fn transform_select_query(&mut self, node: SelectQueryNode) -> SelectQueryNode {
        let mut node = select_query_children(self, node);
        node.joins = deduplicate(node.joins);
        node
    }

    fn transform_update_query(&mut self, node: UpdateQueryNode) -> UpdateQueryNode {
        let mut node = update_query_children(self, node);
        node.joins = deduplicate(node.joins);
        node
    }

    fn transform_delete_query(&mut self, node: DeleteQueryNode) -> DeleteQueryNode {
        let mut node = delete_query_children(self, node);
        node.joins = deduplicate(node.joins);
        node
    }
}
