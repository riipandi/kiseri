//! Mirrors Kysely's `operation-node/operation-node-visitor.ts`.

use super::{
    AddColumnNode, AddConstraintNode, AddIndexNode, AggregateFunctionNode, AliasNode, AlterColumnNode,
    AlterTableColumnAlterationNode, AlterTableNode, AndNode, BinaryOperationNode, CaseNode, CastNode,
    CheckConstraintNode, ColumnDefinitionNode, ColumnNode, ColumnUpdateNode, CommonTableExpressionNameNode,
    CommonTableExpressionNode, ConstraintNode, CreateIndexNode, CreateTableNode, DataTypeNode, DefaultInsertValueNode,
    DefaultValueNode, DeleteQueryNode, DropColumnNode, DropConstraintNode, DropIndexNode, DropTableNode, ExplainNode,
    ExpressionNode, ForeignKeyConstraintNode, FromNode, FunctionNode, GeneratedNode, GroupByItemNode, GroupByNode,
    HavingNode, IdentifierNode, InsertQueryNode, JoinNode, JsonOperatorChainNode, JsonPathLegNode, JsonPathNode,
    JsonReferenceNode, JsonTraversal, LimitNode, MergeAction, MergeQueryNode, MergeWhenNode, ModifyColumnNode,
    OffsetNode, OnConflictNode, OnDuplicateKeyNode, OnNode, Op, OperatorNode, OrNode, OrderByItemNode, OrderByNode,
    OverNode, ParensNode, PartitionByItemNode, PartitionByNode, PrimaryKeyConstraintNode, PrimitiveValueListNode,
    RawNode, ReferenceColumn, ReferenceNode, ReferencesNode, RenameColumnNode, RenameConstraintNode, ReturningNode,
    RootNode, SchemableIdentifierNode, SelectAllNode, SelectModifierNode, SelectQueryNode, SelectionNode,
    SelectionNodeChild, SetOperationNode, TableNode, UnaryOperationNode, UniqueConstraintNode, UpdateQueryNode,
    UsingNode, ValueListNode, ValueNode, ValuesItemNode, ValuesNode, WhenNode, WhereNode, WithNode,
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
            RootNode::Merge(n) => self.visit_merge_query(n),
            RootNode::Raw(n) => self.visit_raw(n),
            RootNode::CreateTable(n) => self.visit_create_table(n),
            RootNode::AlterTable(n) => self.visit_alter_table(n),
            RootNode::DropTable(n) => self.visit_drop_table(n),
            RootNode::CreateIndex(n) => self.visit_create_index(n),
            RootNode::DropIndex(n) => self.visit_drop_index(n),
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
            ExpressionNode::DataType(n) => self.visit_data_type(n),
            ExpressionNode::Cast(n) => self.visit_cast(n),
            ExpressionNode::Function(n) => self.visit_function(n),
            ExpressionNode::AggregateFunction(n) => self.visit_aggregate_function(n),
            ExpressionNode::Case(n) => self.visit_case(n),
            ExpressionNode::OrderByItem(n) => self.visit_order_by_item(n),
            ExpressionNode::JsonReference(n) => self.visit_json_reference(n),
        }
    }

    /// Visits the children of the `SelectQueryNode`.
    fn visit_select_query(&mut self, node: &SelectQueryNode) {
        if let Some(n) = &node.with {
            self.visit_with(n);
        }
        if let Some(n) = &node.from {
            self.visit_from(n);
        }
        for n in &node.distinct_on {
            self.visit_expression(n);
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
        for n in &node.set_operations {
            self.visit_set_operation(n);
        }
        for n in &node.end_modifiers {
            self.visit_select_modifier(n);
        }
        for n in &node.raw_end_modifiers {
            self.visit_expression(n);
        }
        if let Some(n) = &node.explain {
            self.visit_explain(n);
        }
    }

    /// Visits the children of the `InsertQueryNode`.
    fn visit_insert_query(&mut self, node: &InsertQueryNode) {
        if let Some(n) = &node.with {
            self.visit_with(n);
        }
        if let Some(n) = &node.into {
            self.visit_table(n);
        }
        for n in &node.columns {
            self.visit_column(n);
        }
        if let Some(n) = &node.values {
            self.visit_values(n);
        }
        if let Some(n) = &node.expression {
            self.visit_expression(n);
        }
        if let Some(n) = &node.on_conflict {
            self.visit_on_conflict(n);
        }
        if let Some(n) = &node.on_duplicate_key {
            self.visit_on_duplicate_key(n);
        }
        if let Some(n) = &node.returning {
            self.visit_returning(n);
        }
        for n in &node.end_modifiers {
            self.visit_expression(n);
        }
        if let Some(n) = &node.explain {
            self.visit_explain(n);
        }
    }

    /// Visits the children of the `MergeQueryNode`.
    fn visit_merge_query(&mut self, node: &MergeQueryNode) {
        if let Some(n) = &node.with {
            self.visit_with(n);
        }
        self.visit_expression(&node.into);
        self.visit_join(&node.using);
        for n in &node.whens {
            self.visit_merge_when(n);
        }
        if let Some(n) = &node.returning {
            self.visit_returning(n);
        }
    }

    /// Visits the children of the `MergeWhenNode`.
    fn visit_merge_when(&mut self, node: &MergeWhenNode) {
        if let Some(n) = &node.condition {
            self.visit_expression(n);
        }
        match &node.action {
            MergeAction::Delete | MergeAction::DoNothing => {}
            MergeAction::Update(updates) => {
                for n in updates {
                    self.visit_column_update(n);
                }
            }
            MergeAction::Insert { columns, values } => {
                for n in columns {
                    self.visit_column(n);
                }
                for n in values {
                    self.visit_expression(n);
                }
            }
        }
    }

    /// Visits the children of the `UpdateQueryNode`.
    fn visit_update_query(&mut self, node: &UpdateQueryNode) {
        if let Some(n) = &node.with {
            self.visit_with(n);
        }
        for n in &node.tables {
            self.visit_expression(n);
        }
        if let Some(n) = &node.from {
            self.visit_from(n);
        }
        for n in &node.joins {
            self.visit_join(n);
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
        if let Some(n) = &node.order_by {
            self.visit_order_by(n);
        }
        if let Some(n) = &node.limit {
            self.visit_limit(n);
        }
        for n in &node.end_modifiers {
            self.visit_expression(n);
        }
        if let Some(n) = &node.explain {
            self.visit_explain(n);
        }
    }

    /// Visits the children of the `DeleteQueryNode`.
    fn visit_delete_query(&mut self, node: &DeleteQueryNode) {
        if let Some(n) = &node.with {
            self.visit_with(n);
        }
        self.visit_from(&node.from);
        if let Some(n) = &node.using {
            self.visit_using(n);
        }
        for n in &node.joins {
            self.visit_join(n);
        }
        if let Some(n) = &node.where_ {
            self.visit_where(n);
        }
        if let Some(n) = &node.returning {
            self.visit_returning(n);
        }
        if let Some(n) = &node.order_by {
            self.visit_order_by(n);
        }
        if let Some(n) = &node.limit {
            self.visit_limit(n);
        }
        for n in &node.end_modifiers {
            self.visit_expression(n);
        }
        if let Some(n) = &node.explain {
            self.visit_explain(n);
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

    /// Visits the children of the `ExplainNode`.
    ///
    /// Since v0.5.0.
    fn visit_explain(&mut self, node: &ExplainNode) {
        if let Some(n) = &node.options {
            self.visit_expression(n);
        }
    }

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

    /// Visits the children of the `JsonReferenceNode`.
    fn visit_json_reference(&mut self, node: &JsonReferenceNode) {
        self.visit_reference(&node.reference);
        match &node.traversal {
            JsonTraversal::Path(n) => self.visit_json_path(n),
            JsonTraversal::OperatorChain(n) => self.visit_json_operator_chain(n),
        }
    }

    /// Visits the children of the `JsonPathNode`.
    fn visit_json_path(&mut self, node: &JsonPathNode) {
        if let Some(n) = &node.in_operator {
            self.visit_operator(n);
        }
        for n in &node.path_legs {
            self.visit_json_path_leg(n);
        }
    }

    /// Visits the `JsonPathLegNode`, which has no children.
    fn visit_json_path_leg(&mut self, _node: &JsonPathLegNode) {}

    /// Visits the children of the `JsonOperatorChainNode`.
    fn visit_json_operator_chain(&mut self, node: &JsonOperatorChainNode) {
        self.visit_operator(&node.operator);
        for n in &node.values {
            self.visit_value(n);
        }
    }

    /// Visits the children of the `CastNode`.
    fn visit_cast(&mut self, node: &CastNode) {
        self.visit_expression(&node.node);
        self.visit_expression(&node.data_type);
    }

    /// Visits the children of the `FunctionNode`.
    fn visit_function(&mut self, node: &FunctionNode) {
        for n in &node.arguments {
            self.visit_expression(n);
        }
    }

    /// Visits the children of the `AggregateFunctionNode`.
    fn visit_aggregate_function(&mut self, node: &AggregateFunctionNode) {
        for n in &node.aggregated {
            self.visit_expression(n);
        }
        if let Some(n) = &node.order_by {
            self.visit_order_by(n);
        }
        if let Some(n) = &node.within_group {
            self.visit_order_by(n);
        }
        if let Some(n) = &node.filter {
            self.visit_where(n);
        }
        if let Some(n) = &node.over {
            self.visit_over(n);
        }
    }

    /// Visits the children of the `OverNode`.
    fn visit_over(&mut self, node: &OverNode) {
        if let Some(n) = &node.partition_by {
            self.visit_partition_by(n);
        }
        if let Some(n) = &node.order_by {
            self.visit_order_by(n);
        }
    }

    /// Visits the children of the `PartitionByNode`.
    fn visit_partition_by(&mut self, node: &PartitionByNode) {
        for n in &node.items {
            self.visit_partition_by_item(n);
        }
    }

    /// Visits the children of the `PartitionByItemNode`.
    fn visit_partition_by_item(&mut self, node: &PartitionByItemNode) {
        self.visit_expression(&node.partition_by);
    }

    /// Visits the children of the `CaseNode`.
    fn visit_case(&mut self, node: &CaseNode) {
        if let Some(n) = &node.value {
            self.visit_expression(n);
        }
        for n in &node.when {
            self.visit_when(n);
        }
        if let Some(n) = &node.else_ {
            self.visit_expression(n);
        }
    }

    /// Visits the children of the `WhenNode`.
    fn visit_when(&mut self, node: &WhenNode) {
        self.visit_expression(&node.condition);
        if let Some(n) = &node.result {
            self.visit_expression(n);
        }
    }

    /// Visits the children of the `ParensNode`.
    fn visit_parens(&mut self, node: &ParensNode) {
        self.visit_expression(&node.node);
    }

    /// Visits the children of the `WithNode`.
    fn visit_with(&mut self, node: &WithNode) {
        for n in &node.expressions {
            self.visit_common_table_expression(n);
        }
    }

    /// Visits the children of the `CommonTableExpressionNode`.
    fn visit_common_table_expression(&mut self, node: &CommonTableExpressionNode) {
        self.visit_common_table_expression_name(&node.name);
        self.visit_expression(&node.expression);
    }

    /// Visits the children of the `CommonTableExpressionNameNode`.
    fn visit_common_table_expression_name(&mut self, node: &CommonTableExpressionNameNode) {
        self.visit_table(&node.table);
        for n in &node.columns {
            self.visit_column(n);
        }
    }

    /// Visits the children of the `SetOperationNode`.
    fn visit_set_operation(&mut self, node: &SetOperationNode) {
        self.visit_expression(&node.expression);
    }

    /// Visits the children of the `OnDuplicateKeyNode`.
    fn visit_on_duplicate_key(&mut self, node: &OnDuplicateKeyNode) {
        for n in &node.updates {
            self.visit_column_update(n);
        }
    }

    /// Visits the children of the `OnConflictNode`.
    fn visit_on_conflict(&mut self, node: &OnConflictNode) {
        for n in &node.columns {
            self.visit_column(n);
        }
        if let Some(n) = &node.constraint {
            self.visit_identifier(n);
        }
        if let Some(n) = &node.index_expression {
            self.visit_expression(n);
        }
        if let Some(n) = &node.index_where {
            self.visit_where(n);
        }
        for n in node.updates.iter().flatten() {
            self.visit_column_update(n);
        }
        if let Some(n) = &node.update_where {
            self.visit_where(n);
        }
    }

    /// Visits the children of the `FromNode`.
    fn visit_from(&mut self, node: &FromNode) {
        for n in &node.froms {
            self.visit_expression(n);
        }
    }

    /// Visits the children of the `UsingNode`.
    fn visit_using(&mut self, node: &UsingNode) {
        for n in &node.tables {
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

    /// Visits the `DataTypeNode`.
    fn visit_data_type(&mut self, _node: &DataTypeNode) {}

    /// Visits the children of the `DefaultValueNode`.
    fn visit_default_value(&mut self, node: &DefaultValueNode) {
        self.visit_expression(&node.default_value);
    }

    /// Visits the children of the `GeneratedNode`.
    fn visit_generated(&mut self, node: &GeneratedNode) {
        if let Some(n) = &node.expression {
            self.visit_expression(n);
        }
    }

    /// Visits the children of the `ReferencesNode`.
    fn visit_references(&mut self, node: &ReferencesNode) {
        self.visit_table(&node.table);
        for n in &node.columns {
            self.visit_column(n);
        }
    }

    /// Visits the children of the `CheckConstraintNode`.
    fn visit_check_constraint(&mut self, node: &CheckConstraintNode) {
        self.visit_expression(&node.expression);
        if let Some(n) = &node.name {
            self.visit_identifier(n);
        }
    }

    /// Visits the children of the `PrimaryKeyConstraintNode`.
    fn visit_primary_key_constraint(&mut self, node: &PrimaryKeyConstraintNode) {
        for n in &node.columns {
            self.visit_column(n);
        }
        if let Some(n) = &node.name {
            self.visit_identifier(n);
        }
    }

    /// Visits the children of the `UniqueConstraintNode`.
    fn visit_unique_constraint(&mut self, node: &UniqueConstraintNode) {
        for n in &node.columns {
            self.visit_column(n);
        }
        if let Some(n) = &node.name {
            self.visit_identifier(n);
        }
    }

    /// Visits the children of the `ForeignKeyConstraintNode`.
    fn visit_foreign_key_constraint(&mut self, node: &ForeignKeyConstraintNode) {
        for n in &node.columns {
            self.visit_column(n);
        }
        self.visit_references(&node.references);
        if let Some(n) = &node.name {
            self.visit_identifier(n);
        }
    }

    /// Visits the node held by the given `ConstraintNode`.
    fn visit_constraint(&mut self, node: &ConstraintNode) {
        match node {
            ConstraintNode::PrimaryKey(n) => self.visit_primary_key_constraint(n),
            ConstraintNode::Unique(n) => self.visit_unique_constraint(n),
            ConstraintNode::Check(n) => self.visit_check_constraint(n),
            ConstraintNode::ForeignKey(n) => self.visit_foreign_key_constraint(n),
        }
    }

    /// Visits the children of the `ColumnDefinitionNode`.
    fn visit_column_definition(&mut self, node: &ColumnDefinitionNode) {
        self.visit_column(&node.column);
        self.visit_expression(&node.data_type);
        if let Some(n) = &node.references {
            self.visit_references(n);
        }
        if let Some(n) = &node.default_to {
            self.visit_default_value(n);
        }
        if let Some(n) = &node.check {
            self.visit_check_constraint(n);
        }
        if let Some(n) = &node.generated {
            self.visit_generated(n);
        }
        for n in &node.front_modifiers {
            self.visit_expression(n);
        }
        for n in &node.end_modifiers {
            self.visit_expression(n);
        }
    }

    /// Visits the children of the `CreateTableNode`.
    fn visit_create_table(&mut self, node: &CreateTableNode) {
        self.visit_table(&node.table);
        for n in &node.columns {
            self.visit_column_definition(n);
        }
        for n in &node.constraints {
            self.visit_constraint(n);
        }
        for n in &node.front_modifiers {
            self.visit_expression(n);
        }
        for n in &node.end_modifiers {
            self.visit_expression(n);
        }
        if let Some(n) = &node.select_query {
            self.visit_expression(n);
        }
    }

    /// Visits the children of the `DropTableNode`.
    fn visit_drop_table(&mut self, node: &DropTableNode) {
        self.visit_table(&node.table);
    }

    /// Visits the children of the `AddColumnNode`.
    fn visit_add_column(&mut self, node: &AddColumnNode) {
        self.visit_column_definition(&node.column);
    }

    /// Visits the children of the `DropColumnNode`.
    fn visit_drop_column(&mut self, node: &DropColumnNode) {
        self.visit_column(&node.column);
    }

    /// Visits the children of the `RenameColumnNode`.
    fn visit_rename_column(&mut self, node: &RenameColumnNode) {
        self.visit_column(&node.column);
        self.visit_column(&node.rename_to);
    }

    /// Visits the children of the `AlterColumnNode`.
    fn visit_alter_column(&mut self, node: &AlterColumnNode) {
        self.visit_column(&node.column);
        if let Some(n) = &node.data_type {
            self.visit_expression(n);
        }
        if let Some(n) = &node.set_default {
            self.visit_expression(n);
        }
    }

    /// Visits the children of the `AddConstraintNode`.
    fn visit_add_constraint(&mut self, node: &AddConstraintNode) {
        self.visit_constraint(&node.constraint);
    }

    /// Visits the children of the `DropConstraintNode`.
    fn visit_drop_constraint(&mut self, node: &DropConstraintNode) {
        self.visit_identifier(&node.constraint_name);
    }

    /// Visits the children of the `RenameConstraintNode`.
    fn visit_rename_constraint(&mut self, node: &RenameConstraintNode) {
        self.visit_identifier(&node.old_name);
        self.visit_identifier(&node.new_name);
    }

    /// Visits the children of the `AlterTableNode`.
    fn visit_alter_table(&mut self, node: &AlterTableNode) {
        self.visit_table(&node.table);
        if let Some(n) = &node.rename_to {
            self.visit_table(n);
        }
        if let Some(n) = &node.set_schema {
            self.visit_identifier(n);
        }
        for n in &node.column_alterations {
            match n {
                AlterTableColumnAlterationNode::AddColumn(n) => self.visit_add_column(n),
                AlterTableColumnAlterationNode::DropColumn(n) => self.visit_drop_column(n),
                AlterTableColumnAlterationNode::RenameColumn(n) => self.visit_rename_column(n),
                AlterTableColumnAlterationNode::AlterColumn(n) => self.visit_alter_column(n),
                AlterTableColumnAlterationNode::ModifyColumn(n) => self.visit_modify_column(n),
            }
        }
        if let Some(n) = &node.add_constraint {
            self.visit_add_constraint(n);
        }
        if let Some(n) = &node.drop_constraint {
            self.visit_drop_constraint(n);
        }
        if let Some(n) = &node.rename_constraint {
            self.visit_rename_constraint(n);
        }
        if let Some(n) = &node.add_index {
            self.visit_add_index(n);
        }
    }

    /// Visits the children of the `ModifyColumnNode`.
    fn visit_modify_column(&mut self, node: &ModifyColumnNode) {
        self.visit_column_definition(&node.column);
    }

    /// Visits the children of the `AddIndexNode`.
    fn visit_add_index(&mut self, node: &AddIndexNode) {
        self.visit_identifier(&node.name);
        for n in &node.columns {
            self.visit_expression(n);
        }
        if let Some(n) = &node.using {
            self.visit_raw(n);
        }
    }

    /// Visits the children of the `CreateIndexNode`.
    fn visit_create_index(&mut self, node: &CreateIndexNode) {
        self.visit_identifier(&node.name);
        if let Some(n) = &node.table {
            self.visit_table(n);
        }
        for n in &node.columns {
            self.visit_expression(n);
        }
        if let Some(n) = &node.using {
            self.visit_raw(n);
        }
        if let Some(n) = &node.where_ {
            self.visit_where(n);
        }
    }

    /// Visits the children of the `DropIndexNode`.
    fn visit_drop_index(&mut self, node: &DropIndexNode) {
        self.visit_schemable_identifier(&node.name);
        if let Some(n) = &node.table {
            self.visit_table(n);
        }
    }
}
