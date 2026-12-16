//! Mirrors Kysely's `query-builder/over-builder.ts`.

use super::keep;
use crate::operation_node::{ExpressionNode, OrderByNode, OverNode, PartitionByItemNode, PartitionByNode};
use crate::parser::order_by_parser::IntoOrderBy;
use crate::parser::reference_parser::{IntoNames, parse_string_reference};
use crate::{Error, Result};

/// Builds the window of an aggregate function, in the callback of
/// [`over`](super::AggregateFunctionBuilder::over): `over(partition by .. order by ..)`.
///
/// There is no frame clause, as in Kysely; raw SQL covers it.
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri_postgres::PostgresDialect;
///
/// let db = Kiseri::new(PostgresDialect::compile_only());
/// let query = db
///     .select_from("wizard")
///     .select("first_name")
///     .select_expr(|eb| {
///         [eb.fn_()
///             .agg("row_number", ())
///             .over(|over| over.partition_by("house_id").order_by(("year", "desc")))
///             .as_("place")]
///     })
///     .compile()?;
/// assert_eq!(
///     query.sql,
///     r#"select "first_name", row_number() over(partition by "house_id" order by "year" desc) as "place" from "wizard""#
/// );
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// Since v0.1.0.
#[derive(Clone, Debug, Default)]
pub struct OverBuilder {
    node: OverNode,
    error: Option<Error>,
}

impl OverBuilder {
    /// Adds columns to the `partition by` clause: one name or a list of references.
    ///
    /// Since v0.1.0.
    pub fn partition_by(mut self, columns: impl IntoNames) -> Self {
        let items = columns
            .into_names()
            .iter()
            .map(|name| {
                parse_string_reference(name).map(|reference| PartitionByItemNode {
                    partition_by: ExpressionNode::Reference(reference),
                })
            })
            .collect::<Result<Vec<_>>>();
        if let Some(items) = keep(&mut self.error, items) {
            match &mut self.node.partition_by {
                Some(partition_by) => partition_by.items.extend(items),
                None => self.node.partition_by = Some(PartitionByNode { items }),
            }
        }
        self
    }

    /// Adds a sort key to the `order by` clause of the window, like
    /// [`order_by`](super::SelectQueryBuilder::order_by).
    ///
    /// Since v0.1.0.
    pub fn order_by(mut self, sort: impl IntoOrderBy) -> Self {
        if let Some(item) = keep(&mut self.error, sort.into_order_by()) {
            match &mut self.node.order_by {
                Some(order_by) => order_by.items.push(item),
                None => self.node.order_by = Some(OrderByNode { items: vec![item] }),
            }
        }
        self
    }

    pub(crate) fn into_node(self) -> Result<OverNode> {
        match self.error {
            Some(error) => Err(error),
            None => Ok(self.node),
        }
    }
}
