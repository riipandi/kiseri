//! The query tree: one struct per kind of SQL fragment, as in Kysely's `operation-node/` folder.
//!
//! Builders produce the tree, plugins rewrite it with [`OperationNodeTransformer`], and a dialect's
//! compiler walks it to write SQL.
//!
//! Since v0.1.0.

mod alias_node;
mod and_node;
mod binary_operation_node;
mod column_node;
mod column_update_node;
mod default_insert_value_node;
mod delete_query_node;
mod expression_node;
mod from_node;
mod group_by_item_node;
mod group_by_node;
mod having_node;
mod identifier_node;
mod insert_query_node;
mod join_node;
mod limit_node;
mod offset_node;
mod on_node;
mod operation_node_transformer;
mod operation_node_visitor;
mod operator_node;
mod or_node;
mod order_by_item_node;
mod order_by_node;
mod parens_node;
mod primitive_value_list_node;
mod raw_node;
mod reference_node;
mod returning_node;
mod root_node;
mod schemable_identifier_node;
mod select_all_node;
mod select_modifier_node;
mod select_query_node;
mod selection_node;
mod table_node;
mod unary_operation_node;
mod update_query_node;
mod value_list_node;
mod value_node;
mod values_node;
mod where_node;

pub use alias_node::AliasNode;
pub use and_node::AndNode;
pub use binary_operation_node::BinaryOperationNode;
pub use column_node::ColumnNode;
pub use column_update_node::ColumnUpdateNode;
pub use default_insert_value_node::DefaultInsertValueNode;
pub use delete_query_node::DeleteQueryNode;
pub use expression_node::ExpressionNode;
pub use from_node::FromNode;
pub use group_by_item_node::GroupByItemNode;
pub use group_by_node::GroupByNode;
pub use having_node::HavingNode;
pub use identifier_node::IdentifierNode;
pub use insert_query_node::InsertQueryNode;
pub use join_node::{JoinNode, JoinType};
pub use limit_node::LimitNode;
pub use offset_node::OffsetNode;
pub use on_node::OnNode;
pub use operation_node_transformer::OperationNodeTransformer;
pub use operation_node_visitor::OperationNodeVisitor;
pub use operator_node::{Op, OperatorNode};
pub use or_node::OrNode;
pub use order_by_item_node::OrderByItemNode;
pub use order_by_node::OrderByNode;
pub use parens_node::ParensNode;
pub use primitive_value_list_node::PrimitiveValueListNode;
pub use raw_node::RawNode;
pub use reference_node::{ReferenceColumn, ReferenceNode};
pub use returning_node::ReturningNode;
pub use root_node::RootNode;
pub use schemable_identifier_node::SchemableIdentifierNode;
pub use select_all_node::SelectAllNode;
pub use select_modifier_node::{SelectModifier, SelectModifierNode};
pub use select_query_node::SelectQueryNode;
pub use selection_node::{SelectionNode, SelectionNodeChild};
pub use table_node::TableNode;
pub use unary_operation_node::UnaryOperationNode;
pub use update_query_node::UpdateQueryNode;
pub use value_list_node::ValueListNode;
pub use value_node::ValueNode;
pub use values_node::{ValuesItemNode, ValuesNode};
pub use where_node::WhereNode;

#[cfg(test)]
mod tests;
