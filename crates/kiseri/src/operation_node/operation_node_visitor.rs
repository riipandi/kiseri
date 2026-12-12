//! Mirrors Kysely's `operation-node/operation-node-visitor.ts`.

use super::{
    AliasNode, AndNode, BinaryOperationNode, ColumnNode, ColumnUpdateNode, DefaultInsertValueNode, DeleteQueryNode,
    ExpressionNode, FromNode, GroupByItemNode, GroupByNode, HavingNode, IdentifierNode, InsertQueryNode, JoinNode,
    LimitNode, OffsetNode, OnNode, Op, OperatorNode, OrNode, OrderByItemNode, OrderByNode, ParensNode,
    PrimitiveValueListNode, RawNode, ReferenceColumn, ReferenceNode, ReturningNode, RootNode, SchemableIdentifierNode,
    SelectAllNode, SelectModifierNode, SelectQueryNode, SelectionNode, SelectionNodeChild, TableNode,
    UnaryOperationNode, UpdateQueryNode, ValueListNode, ValueNode, ValuesItemNode, ValuesNode, WhereNode,
};

/// Walks an operation-node tree by reference.
///
/// The defaults visit every child in field order, so an implementation overrides only the kinds
/// it cares about. An overriding method that still wants its children visited has to do that
/// itself.
///
/// Since v0.1.0.
pub trait OperationNodeVisitor {
    /// Visits the node held by the given `RootNode`.
    fn visit_root(&mut self, node: &RootNode) {
        match node {
            RootNode::Select(n) => self.visit_select_query(n),
            RootNode::Insert(n) => self.visit_insert_query(n),
            RootNode::Update(n) => self.visit_update_query(n),
            RootNode::Delete(n) => self.visit_delete_query(n),
            RootNode::Raw(n) => self.visit_raw(n),
        }
    }

    /// Visits the node held by the given `ExpressionNode`.
    fn visit_expression(&mut self, node: &ExpressionNode) {
        match node {
            ExpressionNode::Alias(n) => self.visit_alias(n),
            ExpressionNode::And(n) => self.visit_and(n),
            ExpressionNode::Or(n) => self.visit_or(n),
            ExpressionNode::Parens(n) => self.visit_parens(n),
            ExpressionNode::BinaryOperation(n) => self.visit_binary_operation(n),
            ExpressionNode::UnaryOperation(n) => self.visit_unary_operation(n),
            ExpressionNode::Value(n) => self.visit_value(n),
            ExpressionNode::ValueList(n) => self.visit_value_list(n),
            ExpressionNode::PrimitiveValueList(n) => self.visit_primitive_value_list(n),
            ExpressionNode::Reference(n) => self.visit_reference(n),
            ExpressionNode::Column(n) => self.visit_column(n),
            ExpressionNode::Identifier(n) => self.visit_identifier(n),
            ExpressionNode::Table(n) => self.visit_table(n),
            ExpressionNode::SelectAll(n) => self.visit_select_all(n),
            ExpressionNode::DefaultInsertValue(n) => self.visit_default_insert_value(n),
            ExpressionNode::Raw(n) => self.visit_raw(n),
            ExpressionNode::SelectQuery(n) => self.visit_select_query(n),
        }
    }

    /// Visits the children of the `SelectQueryNode`.
    fn visit_select_query(&mut self, node: &SelectQueryNode) {
        if let Some(n) = &node.from {
            self.visit_from(n);
        }
        for n in &node.front_modifiers {
            self.visit_select_modifier(n);
        }
        for n in &node.selections {
            self.visit_selection(n);
        }
        for n in &node.joins {
            self.visit_join(n);
        }
        if let Some(n) = &node.group_by {
            self.visit_group_by(n);
        }
        if let Some(n) = &node.order_by {
            self.visit_order_by(n);
        }
        if let Some(n) = &node.where_ {
            self.visit_where(n);
        }
        if let Some(n) = &node.limit {
            self.visit_limit(n);
        }
        if let Some(n) = &node.offset {
            self.visit_offset(n);
        }
        if let Some(n) = &node.having {
            self.visit_having(n);
        }
    }

    /// Visits the children of the `InsertQueryNode`.
    fn visit_insert_query(&mut self, node: &InsertQueryNode) {
        if let Some(n) = &node.into {
            self.visit_table(n);
        }
        for n in &node.columns {
            self.visit_column(n);
        }
        if let Some(n) = &node.values {
            self.visit_values(n);
        }
        if let Some(n) = &node.returning {
            self.visit_returning(n);
        }
    }

    /// Visits the children of the `UpdateQueryNode`.
    fn visit_update_query(&mut self, node: &UpdateQueryNode) {
        if let Some(n) = &node.table {
            self.visit_expression(n);
        }
        if let Some(n) = &node.where_ {
            self.visit_where(n);
        }
        for n in &node.updates {
            self.visit_column_update(n);
        }
        if let Some(n) = &node.returning {
            self.visit_returning(n);
        }
    }

    /// Visits the children of the `DeleteQueryNode`.
    fn visit_delete_query(&mut self, node: &DeleteQueryNode) {
        self.visit_from(&node.from);
        if let Some(n) = &node.where_ {
            self.visit_where(n);
        }
        if let Some(n) = &node.returning {
            self.visit_returning(n);
        }
    }

    /// Visits the children of the `RawNode`.
    fn visit_raw(&mut self, node: &RawNode) {
        for n in node.parameters() {
            self.visit_expression(n);
        }
    }

    /// Visits the children of the `ReferenceNode`.
    fn visit_reference(&mut self, node: &ReferenceNode) {
        match &node.column {
            ReferenceColumn::Column(n) => self.visit_column(n),
            ReferenceColumn::SelectAll(n) => self.visit_select_all(n),
        }
        if let Some(n) = &node.table {
            self.visit_table(n);
        }
    }

    /// Visits the children of the `ColumnNode`.
    fn visit_column(&mut self, node: &ColumnNode) {
        self.visit_identifier(&node.column);
    }

    /// Visits the children of the `IdentifierNode`.
    fn visit_identifier(&mut self, _node: &IdentifierNode) {}

    /// Visits the children of the `SchemableIdentifierNode`.
    fn visit_schemable_identifier(&mut self, node: &SchemableIdentifierNode) {
        if let Some(n) = &node.schema {
            self.visit_identifier(n);
        }
        self.visit_identifier(&node.identifier);
    }

    /// Visits the children of the `AliasNode`.
    fn visit_alias(&mut self, node: &AliasNode) {
        self.visit_expression(&node.node);
        self.visit_identifier(&node.alias);
    }

    /// Visits the children of the `TableNode`.
    fn visit_table(&mut self, node: &TableNode) {
        self.visit_schemable_identifier(&node.table);
    }

    /// Visits the children of the `SelectionNode`.
    fn visit_selection(&mut self, node: &SelectionNode) {
        match &node.selection {
            SelectionNodeChild::Reference(n) => self.visit_reference(n),
            SelectionNodeChild::Column(n) => self.visit_column(n),
            SelectionNodeChild::Alias(n) => self.visit_alias(n),
            SelectionNodeChild::SelectAll(n) => self.visit_select_all(n),
        }
    }

    /// Visits the children of the `SelectModifierNode`.
    fn visit_select_modifier(&mut self, _node: &SelectModifierNode) {}

    /// Visits the children of the `SelectAllNode`.
    fn visit_select_all(&mut self, _node: &SelectAllNode) {}

    /// Visits the children of the `ValueNode`.
    fn visit_value(&mut self, _node: &ValueNode) {}

    /// Visits the children of the `ValueListNode`.
    fn visit_value_list(&mut self, node: &ValueListNode) {
        for n in &node.values {
            self.visit_expression(n);
        }
    }

    /// Visits the children of the `PrimitiveValueListNode`.
    fn visit_primitive_value_list(&mut self, _node: &PrimitiveValueListNode) {}

    /// Visits the children of the `BinaryOperationNode`.
    fn visit_binary_operation(&mut self, node: &BinaryOperationNode) {
        self.visit_expression(&node.left_operand);
        self.visit_operator(&node.operator);
        self.visit_expression(&node.right_operand);
    }

    /// Visits the children of the `UnaryOperationNode`.
    fn visit_unary_operation(&mut self, node: &UnaryOperationNode) {
        self.visit_operator(&node.operator);
        self.visit_expression(&node.operand);
    }

    /// Visits the children of the `OperatorNode`.
    fn visit_operator(&mut self, node: &OperatorNode) {
        if let Op::Custom(raw) = &node.operator {
            self.visit_raw(raw);
        }
    }

    /// Visits the children of the `AndNode`.
    fn visit_and(&mut self, node: &AndNode) {
        self.visit_expression(&node.left);
        self.visit_expression(&node.right);
    }

    /// Visits the children of the `OrNode`.
    fn visit_or(&mut self, node: &OrNode) {
        self.visit_expression(&node.left);
        self.visit_expression(&node.right);
    }

    /// Visits the children of the `ParensNode`.
    fn visit_parens(&mut self, node: &ParensNode) {
        self.visit_expression(&node.node);
    }

    /// Visits the children of the `FromNode`.
    fn visit_from(&mut self, node: &FromNode) {
        for n in &node.froms {
            self.visit_expression(n);
        }
    }

    /// Visits the children of the `WhereNode`.
    fn visit_where(&mut self, node: &WhereNode) {
        self.visit_expression(&node.where_);
    }

    /// Visits the children of the `HavingNode`.
    fn visit_having(&mut self, node: &HavingNode) {
        self.visit_expression(&node.having);
    }

    /// Visits the children of the `JoinNode`.
    fn visit_join(&mut self, node: &JoinNode) {
        self.visit_expression(&node.table);
        if let Some(n) = &node.on {
            self.visit_on(n);
        }
    }

    /// Visits the children of the `OnNode`.
    fn visit_on(&mut self, node: &OnNode) {
        self.visit_expression(&node.on);
    }

    /// Visits the children of the `OrderByNode`.
    fn visit_order_by(&mut self, node: &OrderByNode) {
        for n in &node.items {
            self.visit_order_by_item(n);
        }
    }

    /// Visits the children of the `OrderByItemNode`.
    fn visit_order_by_item(&mut self, node: &OrderByItemNode) {
        self.visit_expression(&node.order_by);
        if let Some(n) = &node.direction {
            self.visit_raw(n);
        }
    }

    /// Visits the children of the `GroupByNode`.
    fn visit_group_by(&mut self, node: &GroupByNode) {
        for n in &node.items {
            self.visit_group_by_item(n);
        }
    }

    /// Visits the children of the `GroupByItemNode`.
    fn visit_group_by_item(&mut self, node: &GroupByItemNode) {
        self.visit_expression(&node.group_by);
    }

    /// Visits the children of the `LimitNode`.
    fn visit_limit(&mut self, node: &LimitNode) {
        self.visit_expression(&node.limit);
    }

    /// Visits the children of the `OffsetNode`.
    fn visit_offset(&mut self, node: &OffsetNode) {
        self.visit_expression(&node.offset);
    }

    /// Visits the children of the `ReturningNode`.
    fn visit_returning(&mut self, node: &ReturningNode) {
        for n in &node.selections {
            self.visit_selection(n);
        }
    }

    /// Visits the children of the `ColumnUpdateNode`.
    fn visit_column_update(&mut self, node: &ColumnUpdateNode) {
        self.visit_expression(&node.column);
        self.visit_expression(&node.value);
    }

    /// Visits the children of the `ValuesNode`.
    fn visit_values(&mut self, node: &ValuesNode) {
        for item in &node.values {
            match item {
                ValuesItemNode::ValueList(n) => self.visit_value_list(n),
                ValuesItemNode::PrimitiveValueList(n) => self.visit_primitive_value_list(n),
            }
        }
    }

    /// Visits the children of the `DefaultInsertValueNode`.
    fn visit_default_insert_value(&mut self, _node: &DefaultInsertValueNode) {}
}
