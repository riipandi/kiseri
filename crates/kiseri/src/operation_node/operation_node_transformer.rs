//! Mirrors Kysely's `operation-node/operation-node-transformer.ts`.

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

/// Rewrites an operation-node tree.
///
/// Every method takes a node by value and returns its replacement. The defaults rebuild a node
/// from its transformed children, so an implementation overrides only the kinds it changes.
/// An overriding method that still wants its children transformed has to do that itself.
///
/// Since v0.1.0.
pub trait OperationNodeTransformer {
    /// Rebuilds the given `RootNode` by transforming the node it holds.
    fn transform_root(&mut self, node: RootNode) -> RootNode {
        match node {
            RootNode::Select(n) => RootNode::Select(Box::new(self.transform_select_query(*n))),
            RootNode::Insert(n) => RootNode::Insert(Box::new(self.transform_insert_query(*n))),
            RootNode::Update(n) => RootNode::Update(Box::new(self.transform_update_query(*n))),
            RootNode::Delete(n) => RootNode::Delete(Box::new(self.transform_delete_query(*n))),
            RootNode::Merge(n) => RootNode::Merge(Box::new(self.transform_merge_query(*n))),
            RootNode::Raw(n) => RootNode::Raw(self.transform_raw(n)),
            RootNode::CreateTable(n) => RootNode::CreateTable(Box::new(self.transform_create_table(*n))),
            RootNode::AlterTable(n) => RootNode::AlterTable(Box::new(self.transform_alter_table(*n))),
            RootNode::DropTable(n) => RootNode::DropTable(Box::new(self.transform_drop_table(*n))),
            RootNode::CreateIndex(n) => RootNode::CreateIndex(Box::new(self.transform_create_index(*n))),
            RootNode::DropIndex(n) => RootNode::DropIndex(Box::new(self.transform_drop_index(*n))),
        }
    }

    /// Rebuilds the given `ExpressionNode` by transforming the node it holds.
    fn transform_expression(&mut self, node: ExpressionNode) -> ExpressionNode {
        match node {
            ExpressionNode::Alias(n) => ExpressionNode::Alias(self.transform_alias(n)),
            ExpressionNode::And(n) => ExpressionNode::And(self.transform_and(n)),
            ExpressionNode::Or(n) => ExpressionNode::Or(self.transform_or(n)),
            ExpressionNode::Parens(n) => ExpressionNode::Parens(self.transform_parens(n)),
            ExpressionNode::BinaryOperation(n) => ExpressionNode::BinaryOperation(self.transform_binary_operation(n)),
            ExpressionNode::UnaryOperation(n) => ExpressionNode::UnaryOperation(self.transform_unary_operation(n)),
            ExpressionNode::Value(n) => ExpressionNode::Value(self.transform_value(n)),
            ExpressionNode::ValueList(n) => ExpressionNode::ValueList(self.transform_value_list(n)),
            ExpressionNode::PrimitiveValueList(n) => {
                ExpressionNode::PrimitiveValueList(self.transform_primitive_value_list(n))
            }
            ExpressionNode::Reference(n) => ExpressionNode::Reference(self.transform_reference(n)),
            ExpressionNode::Column(n) => ExpressionNode::Column(self.transform_column(n)),
            ExpressionNode::Identifier(n) => ExpressionNode::Identifier(self.transform_identifier(n)),
            ExpressionNode::Table(n) => ExpressionNode::Table(self.transform_table(n)),
            ExpressionNode::SelectAll(n) => ExpressionNode::SelectAll(self.transform_select_all(n)),
            ExpressionNode::DefaultInsertValue(n) => {
                ExpressionNode::DefaultInsertValue(self.transform_default_insert_value(n))
            }
            ExpressionNode::Raw(n) => ExpressionNode::Raw(self.transform_raw(n)),
            ExpressionNode::SelectQuery(n) => ExpressionNode::SelectQuery(Box::new(self.transform_select_query(*n))),
            ExpressionNode::DataType(n) => ExpressionNode::DataType(self.transform_data_type(n)),
            ExpressionNode::Cast(n) => ExpressionNode::Cast(self.transform_cast(n)),
            ExpressionNode::Function(n) => ExpressionNode::Function(self.transform_function(n)),
            ExpressionNode::AggregateFunction(n) => {
                ExpressionNode::AggregateFunction(Box::new(self.transform_aggregate_function(*n)))
            }
            ExpressionNode::Case(n) => ExpressionNode::Case(Box::new(self.transform_case(*n))),
            ExpressionNode::OrderByItem(n) => ExpressionNode::OrderByItem(Box::new(self.transform_order_by_item(*n))),
            ExpressionNode::JsonReference(n) => {
                ExpressionNode::JsonReference(Box::new(self.transform_json_reference(*n)))
            }
        }
    }

    /// Rebuilds the `SelectQueryNode` from its transformed children.
    fn transform_select_query(&mut self, node: SelectQueryNode) -> SelectQueryNode {
        select_query_children(self, node)
    }

    /// Rebuilds the `InsertQueryNode` from its transformed children.
    fn transform_insert_query(&mut self, node: InsertQueryNode) -> InsertQueryNode {
        insert_query_children(self, node)
    }

    /// Rebuilds the `UpdateQueryNode` from its transformed children.
    fn transform_update_query(&mut self, node: UpdateQueryNode) -> UpdateQueryNode {
        update_query_children(self, node)
    }

    /// Rebuilds the `MergeQueryNode` from its transformed children.
    fn transform_merge_query(&mut self, node: MergeQueryNode) -> MergeQueryNode {
        merge_query_children(self, node)
    }

    /// Rebuilds the `MergeWhenNode` from its transformed children.
    fn transform_merge_when(&mut self, node: MergeWhenNode) -> MergeWhenNode {
        MergeWhenNode {
            matched: node.matched,
            condition: node.condition.map(|n| self.transform_expression(n)),
            action: match node.action {
                MergeAction::Update(updates) => {
                    MergeAction::Update(updates.into_iter().map(|n| self.transform_column_update(n)).collect())
                }
                MergeAction::Insert { columns, values } => MergeAction::Insert {
                    columns: columns.into_iter().map(|n| self.transform_column(n)).collect(),
                    values: values.into_iter().map(|n| self.transform_expression(n)).collect(),
                },
                other => other,
            },
        }
    }

    /// Rebuilds the `DeleteQueryNode` from its transformed children.
    fn transform_delete_query(&mut self, node: DeleteQueryNode) -> DeleteQueryNode {
        delete_query_children(self, node)
    }

    /// Rebuilds the `RawNode` from its transformed children.
    fn transform_raw(&mut self, node: RawNode) -> RawNode {
        let parameters = node
            .parameters()
            .iter()
            .cloned()
            .map(|n| self.transform_expression(n))
            .collect();
        node.with_parameters(parameters)
    }

    /// Rebuilds the `ReferenceNode` from its transformed children.
    fn transform_reference(&mut self, node: ReferenceNode) -> ReferenceNode {
        ReferenceNode {
            column: match node.column {
                ReferenceColumn::Column(n) => ReferenceColumn::Column(self.transform_column(n)),
                ReferenceColumn::SelectAll(n) => ReferenceColumn::SelectAll(self.transform_select_all(n)),
            },
            table: node.table.map(|n| self.transform_table(n)),
        }
    }

    /// Rebuilds the `ColumnNode` from its transformed children.
    fn transform_column(&mut self, node: ColumnNode) -> ColumnNode {
        ColumnNode {
            column: self.transform_identifier(node.column),
        }
    }

    /// Rebuilds the `IdentifierNode` from its transformed children.
    fn transform_identifier(&mut self, node: IdentifierNode) -> IdentifierNode {
        node
    }

    /// Rebuilds the `SchemableIdentifierNode` from its transformed children.
    fn transform_schemable_identifier(&mut self, node: SchemableIdentifierNode) -> SchemableIdentifierNode {
        SchemableIdentifierNode {
            schema: node.schema.map(|n| self.transform_identifier(n)),
            identifier: self.transform_identifier(node.identifier),
        }
    }

    /// Rebuilds the `AliasNode` from its transformed children.
    fn transform_alias(&mut self, node: AliasNode) -> AliasNode {
        AliasNode {
            node: Box::new(self.transform_expression(*node.node)),
            alias: self.transform_identifier(node.alias),
        }
    }

    /// Rebuilds the `TableNode` from its transformed children.
    fn transform_table(&mut self, node: TableNode) -> TableNode {
        TableNode {
            table: self.transform_schemable_identifier(node.table),
        }
    }

    /// Rebuilds the `SelectionNode` from its transformed children.
    fn transform_selection(&mut self, node: SelectionNode) -> SelectionNode {
        SelectionNode {
            selection: match node.selection {
                SelectionNodeChild::Reference(n) => SelectionNodeChild::Reference(self.transform_reference(n)),
                SelectionNodeChild::Column(n) => SelectionNodeChild::Column(self.transform_column(n)),
                SelectionNodeChild::Alias(n) => SelectionNodeChild::Alias(self.transform_alias(n)),
                SelectionNodeChild::SelectAll(n) => SelectionNodeChild::SelectAll(self.transform_select_all(n)),
            },
        }
    }

    /// Rebuilds the `SelectModifierNode` from its transformed children.
    fn transform_select_modifier(&mut self, node: SelectModifierNode) -> SelectModifierNode {
        node
    }

    /// Rebuilds the `ExplainNode` from its transformed children.
    ///
    /// Since v0.5.0.
    fn transform_explain(&mut self, node: ExplainNode) -> ExplainNode {
        ExplainNode {
            format: node.format,
            options: node.options.map(|n| self.transform_expression(n)),
        }
    }

    /// Rebuilds the `SelectAllNode` from its transformed children.
    fn transform_select_all(&mut self, node: SelectAllNode) -> SelectAllNode {
        node
    }

    /// Rebuilds the `ValueNode` from its transformed children.
    fn transform_value(&mut self, node: ValueNode) -> ValueNode {
        node
    }

    /// Rebuilds the `ValueListNode` from its transformed children.
    fn transform_value_list(&mut self, node: ValueListNode) -> ValueListNode {
        ValueListNode {
            values: node.values.into_iter().map(|n| self.transform_expression(n)).collect(),
        }
    }

    /// Rebuilds the `PrimitiveValueListNode` from its transformed children.
    fn transform_primitive_value_list(&mut self, node: PrimitiveValueListNode) -> PrimitiveValueListNode {
        node
    }

    /// Rebuilds the `BinaryOperationNode` from its transformed children.
    fn transform_binary_operation(&mut self, node: BinaryOperationNode) -> BinaryOperationNode {
        BinaryOperationNode {
            left_operand: Box::new(self.transform_expression(*node.left_operand)),
            operator: self.transform_operator(node.operator),
            right_operand: Box::new(self.transform_expression(*node.right_operand)),
        }
    }

    /// Rebuilds the `UnaryOperationNode` from its transformed children.
    fn transform_unary_operation(&mut self, node: UnaryOperationNode) -> UnaryOperationNode {
        UnaryOperationNode {
            operator: self.transform_operator(node.operator),
            operand: Box::new(self.transform_expression(*node.operand)),
        }
    }

    /// Rebuilds the `OperatorNode` from its transformed children.
    fn transform_operator(&mut self, node: OperatorNode) -> OperatorNode {
        match node.operator {
            Op::Custom(raw) => OperatorNode {
                operator: Op::Custom(self.transform_raw(raw)),
            },
            operator => OperatorNode { operator },
        }
    }

    /// Rebuilds the `AndNode` from its transformed children.
    fn transform_and(&mut self, node: AndNode) -> AndNode {
        AndNode {
            left: Box::new(self.transform_expression(*node.left)),
            right: Box::new(self.transform_expression(*node.right)),
        }
    }

    /// Rebuilds the `OrNode` from its transformed children.
    fn transform_or(&mut self, node: OrNode) -> OrNode {
        OrNode {
            left: Box::new(self.transform_expression(*node.left)),
            right: Box::new(self.transform_expression(*node.right)),
        }
    }

    /// Rebuilds the `JsonReferenceNode` from its transformed children.
    fn transform_json_reference(&mut self, node: JsonReferenceNode) -> JsonReferenceNode {
        JsonReferenceNode {
            reference: self.transform_reference(node.reference),
            traversal: match node.traversal {
                JsonTraversal::Path(n) => JsonTraversal::Path(self.transform_json_path(n)),
                JsonTraversal::OperatorChain(n) => JsonTraversal::OperatorChain(self.transform_json_operator_chain(n)),
            },
        }
    }

    /// Rebuilds the `JsonPathNode` from its transformed children.
    fn transform_json_path(&mut self, node: JsonPathNode) -> JsonPathNode {
        JsonPathNode {
            in_operator: node.in_operator.map(|n| self.transform_operator(n)),
            path_legs: node
                .path_legs
                .into_iter()
                .map(|n| self.transform_json_path_leg(n))
                .collect(),
        }
    }

    /// Returns the `JsonPathLegNode` as it is, since it has no children.
    fn transform_json_path_leg(&mut self, node: JsonPathLegNode) -> JsonPathLegNode {
        node
    }

    /// Rebuilds the `JsonOperatorChainNode` from its transformed children.
    fn transform_json_operator_chain(&mut self, node: JsonOperatorChainNode) -> JsonOperatorChainNode {
        JsonOperatorChainNode {
            operator: self.transform_operator(node.operator),
            values: node.values.into_iter().map(|n| self.transform_value(n)).collect(),
        }
    }

    /// Rebuilds the `CastNode` from its transformed children.
    fn transform_cast(&mut self, node: CastNode) -> CastNode {
        CastNode {
            node: Box::new(self.transform_expression(*node.node)),
            data_type: Box::new(self.transform_expression(*node.data_type)),
        }
    }

    /// Rebuilds the `FunctionNode` from its transformed children.
    fn transform_function(&mut self, node: FunctionNode) -> FunctionNode {
        FunctionNode {
            func: node.func,
            arguments: node
                .arguments
                .into_iter()
                .map(|n| self.transform_expression(n))
                .collect(),
        }
    }

    /// Rebuilds the `AggregateFunctionNode` from its transformed children.
    fn transform_aggregate_function(&mut self, node: AggregateFunctionNode) -> AggregateFunctionNode {
        AggregateFunctionNode {
            func: node.func,
            aggregated: node
                .aggregated
                .into_iter()
                .map(|n| self.transform_expression(n))
                .collect(),
            distinct: node.distinct,
            order_by: node.order_by.map(|n| self.transform_order_by(n)),
            within_group: node.within_group.map(|n| self.transform_order_by(n)),
            filter: node.filter.map(|n| self.transform_where(n)),
            over: node.over.map(|n| self.transform_over(n)),
        }
    }

    /// Rebuilds the `OverNode` from its transformed children.
    fn transform_over(&mut self, node: OverNode) -> OverNode {
        OverNode {
            partition_by: node.partition_by.map(|n| self.transform_partition_by(n)),
            order_by: node.order_by.map(|n| self.transform_order_by(n)),
        }
    }

    /// Rebuilds the `PartitionByNode` from its transformed children.
    fn transform_partition_by(&mut self, node: PartitionByNode) -> PartitionByNode {
        PartitionByNode {
            items: node
                .items
                .into_iter()
                .map(|n| self.transform_partition_by_item(n))
                .collect(),
        }
    }

    /// Rebuilds the `PartitionByItemNode` from its transformed children.
    fn transform_partition_by_item(&mut self, node: PartitionByItemNode) -> PartitionByItemNode {
        PartitionByItemNode {
            partition_by: self.transform_expression(node.partition_by),
        }
    }

    /// Rebuilds the `CaseNode` from its transformed children.
    fn transform_case(&mut self, node: CaseNode) -> CaseNode {
        CaseNode {
            value: node.value.map(|n| Box::new(self.transform_expression(*n))),
            when: node.when.into_iter().map(|n| self.transform_when(n)).collect(),
            else_: node.else_.map(|n| Box::new(self.transform_expression(*n))),
            is_statement: node.is_statement,
        }
    }

    /// Rebuilds the `WhenNode` from its transformed children.
    fn transform_when(&mut self, node: WhenNode) -> WhenNode {
        WhenNode {
            condition: Box::new(self.transform_expression(*node.condition)),
            result: node.result.map(|n| Box::new(self.transform_expression(*n))),
        }
    }

    /// Rebuilds the `ParensNode` from its transformed children.
    fn transform_parens(&mut self, node: ParensNode) -> ParensNode {
        ParensNode {
            node: Box::new(self.transform_expression(*node.node)),
        }
    }

    /// Rebuilds the `WithNode` from its transformed children.
    fn transform_with(&mut self, node: WithNode) -> WithNode {
        WithNode {
            expressions: node
                .expressions
                .into_iter()
                .map(|n| self.transform_common_table_expression(n))
                .collect(),
            recursive: node.recursive,
        }
    }

    /// Rebuilds the `CommonTableExpressionNode` from its transformed children.
    fn transform_common_table_expression(&mut self, node: CommonTableExpressionNode) -> CommonTableExpressionNode {
        CommonTableExpressionNode {
            name: self.transform_common_table_expression_name(node.name),
            materialized: node.materialized,
            expression: self.transform_expression(node.expression),
        }
    }

    /// Rebuilds the `CommonTableExpressionNameNode` from its transformed children.
    fn transform_common_table_expression_name(
        &mut self,
        node: CommonTableExpressionNameNode,
    ) -> CommonTableExpressionNameNode {
        CommonTableExpressionNameNode {
            table: self.transform_table(node.table),
            columns: node.columns.into_iter().map(|n| self.transform_column(n)).collect(),
        }
    }

    /// Rebuilds the `SetOperationNode` from its transformed children.
    fn transform_set_operation(&mut self, node: SetOperationNode) -> SetOperationNode {
        SetOperationNode {
            operator: node.operator,
            expression: self.transform_expression(node.expression),
            all: node.all,
        }
    }

    /// Rebuilds the `OnConflictNode` from its transformed children.
    fn transform_on_conflict(&mut self, node: OnConflictNode) -> OnConflictNode {
        OnConflictNode {
            columns: node.columns.into_iter().map(|n| self.transform_column(n)).collect(),
            constraint: node.constraint.map(|n| self.transform_identifier(n)),
            index_expression: node.index_expression.map(|n| self.transform_expression(n)),
            index_where: node.index_where.map(|n| self.transform_where(n)),
            updates: node
                .updates
                .map(|updates| updates.into_iter().map(|n| self.transform_column_update(n)).collect()),
            update_where: node.update_where.map(|n| self.transform_where(n)),
            do_nothing: node.do_nothing,
        }
    }

    /// Rebuilds the `FromNode` from its transformed children.
    fn transform_from(&mut self, node: FromNode) -> FromNode {
        FromNode {
            froms: node.froms.into_iter().map(|n| self.transform_expression(n)).collect(),
        }
    }

    /// Rebuilds the `UsingNode` from its transformed children.
    fn transform_using(&mut self, node: UsingNode) -> UsingNode {
        UsingNode {
            tables: node.tables.into_iter().map(|n| self.transform_expression(n)).collect(),
        }
    }

    /// Rebuilds the `WhereNode` from its transformed children.
    fn transform_where(&mut self, node: WhereNode) -> WhereNode {
        WhereNode {
            where_: self.transform_expression(node.where_),
        }
    }

    /// Rebuilds the `HavingNode` from its transformed children.
    fn transform_having(&mut self, node: HavingNode) -> HavingNode {
        HavingNode {
            having: self.transform_expression(node.having),
        }
    }

    /// Rebuilds the `JoinNode` from its transformed children.
    fn transform_join(&mut self, node: JoinNode) -> JoinNode {
        JoinNode {
            join_type: node.join_type,
            table: self.transform_expression(node.table),
            on: node.on.map(|n| self.transform_on(n)),
        }
    }

    /// Rebuilds the `OnNode` from its transformed children.
    fn transform_on(&mut self, node: OnNode) -> OnNode {
        OnNode {
            on: self.transform_expression(node.on),
        }
    }

    /// Rebuilds the `OrderByNode` from its transformed children.
    fn transform_order_by(&mut self, node: OrderByNode) -> OrderByNode {
        OrderByNode {
            items: node
                .items
                .into_iter()
                .map(|n| self.transform_order_by_item(n))
                .collect(),
        }
    }

    /// Rebuilds the `OrderByItemNode` from its transformed children.
    fn transform_order_by_item(&mut self, node: OrderByItemNode) -> OrderByItemNode {
        OrderByItemNode {
            order_by: self.transform_expression(node.order_by),
            direction: node.direction.map(|n| self.transform_raw(n)),
        }
    }

    /// Rebuilds the `GroupByNode` from its transformed children.
    fn transform_group_by(&mut self, node: GroupByNode) -> GroupByNode {
        GroupByNode {
            items: node
                .items
                .into_iter()
                .map(|n| self.transform_group_by_item(n))
                .collect(),
        }
    }

    /// Rebuilds the `GroupByItemNode` from its transformed children.
    fn transform_group_by_item(&mut self, node: GroupByItemNode) -> GroupByItemNode {
        GroupByItemNode {
            group_by: self.transform_expression(node.group_by),
        }
    }

    /// Rebuilds the `LimitNode` from its transformed children.
    fn transform_limit(&mut self, node: LimitNode) -> LimitNode {
        LimitNode {
            limit: self.transform_expression(node.limit),
        }
    }

    /// Rebuilds the `OffsetNode` from its transformed children.
    fn transform_offset(&mut self, node: OffsetNode) -> OffsetNode {
        OffsetNode {
            offset: self.transform_expression(node.offset),
        }
    }

    /// Rebuilds the `ReturningNode` from its transformed children.
    fn transform_returning(&mut self, node: ReturningNode) -> ReturningNode {
        ReturningNode {
            selections: node
                .selections
                .into_iter()
                .map(|n| self.transform_selection(n))
                .collect(),
        }
    }

    /// Rebuilds the `ColumnUpdateNode` from its transformed children.
    fn transform_column_update(&mut self, node: ColumnUpdateNode) -> ColumnUpdateNode {
        ColumnUpdateNode {
            column: self.transform_expression(node.column),
            value: self.transform_expression(node.value),
        }
    }

    /// Rebuilds the `ValuesNode` from its transformed children.
    fn transform_values(&mut self, node: ValuesNode) -> ValuesNode {
        ValuesNode {
            values: node
                .values
                .into_iter()
                .map(|item| match item {
                    ValuesItemNode::ValueList(n) => ValuesItemNode::ValueList(self.transform_value_list(n)),
                    ValuesItemNode::PrimitiveValueList(n) => {
                        ValuesItemNode::PrimitiveValueList(self.transform_primitive_value_list(n))
                    }
                })
                .collect(),
        }
    }

    /// Rebuilds the `DefaultInsertValueNode` from its transformed children.
    fn transform_default_insert_value(&mut self, node: DefaultInsertValueNode) -> DefaultInsertValueNode {
        node
    }

    /// Rebuilds the `DataTypeNode` from its transformed children.
    fn transform_data_type(&mut self, node: DataTypeNode) -> DataTypeNode {
        node
    }

    /// Rebuilds the `DefaultValueNode` from its transformed children.
    fn transform_default_value(&mut self, node: DefaultValueNode) -> DefaultValueNode {
        DefaultValueNode {
            default_value: self.transform_expression(node.default_value),
        }
    }

    /// Rebuilds the `GeneratedNode` from its transformed children.
    fn transform_generated(&mut self, node: GeneratedNode) -> GeneratedNode {
        GeneratedNode {
            expression: node.expression.map(|n| self.transform_expression(n)),
            ..node
        }
    }

    /// Rebuilds the `ReferencesNode` from its transformed children.
    fn transform_references(&mut self, node: ReferencesNode) -> ReferencesNode {
        ReferencesNode {
            table: self.transform_table(node.table),
            columns: node.columns.into_iter().map(|n| self.transform_column(n)).collect(),
            on_delete: node.on_delete,
            on_update: node.on_update,
        }
    }

    /// Rebuilds the `CheckConstraintNode` from its transformed children.
    fn transform_check_constraint(&mut self, node: CheckConstraintNode) -> CheckConstraintNode {
        CheckConstraintNode {
            expression: self.transform_expression(node.expression),
            name: node.name.map(|n| self.transform_identifier(n)),
        }
    }

    /// Rebuilds the `PrimaryKeyConstraintNode` from its transformed children.
    fn transform_primary_key_constraint(&mut self, node: PrimaryKeyConstraintNode) -> PrimaryKeyConstraintNode {
        PrimaryKeyConstraintNode {
            columns: node.columns.into_iter().map(|n| self.transform_column(n)).collect(),
            name: node.name.map(|n| self.transform_identifier(n)),
            deferrable: node.deferrable,
            initially_deferred: node.initially_deferred,
        }
    }

    /// Rebuilds the `UniqueConstraintNode` from its transformed children.
    fn transform_unique_constraint(&mut self, node: UniqueConstraintNode) -> UniqueConstraintNode {
        UniqueConstraintNode {
            columns: node.columns.into_iter().map(|n| self.transform_column(n)).collect(),
            name: node.name.map(|n| self.transform_identifier(n)),
            nulls_not_distinct: node.nulls_not_distinct,
            deferrable: node.deferrable,
            initially_deferred: node.initially_deferred,
        }
    }

    /// Rebuilds the `ForeignKeyConstraintNode` from its transformed children.
    fn transform_foreign_key_constraint(&mut self, node: ForeignKeyConstraintNode) -> ForeignKeyConstraintNode {
        ForeignKeyConstraintNode {
            columns: node.columns.into_iter().map(|n| self.transform_column(n)).collect(),
            references: self.transform_references(node.references),
            on_delete: node.on_delete,
            on_update: node.on_update,
            name: node.name.map(|n| self.transform_identifier(n)),
            deferrable: node.deferrable,
            initially_deferred: node.initially_deferred,
        }
    }

    /// Rebuilds the given `ConstraintNode` by transforming the node it holds.
    fn transform_constraint(&mut self, node: ConstraintNode) -> ConstraintNode {
        match node {
            ConstraintNode::PrimaryKey(n) => ConstraintNode::PrimaryKey(self.transform_primary_key_constraint(n)),
            ConstraintNode::Unique(n) => ConstraintNode::Unique(self.transform_unique_constraint(n)),
            ConstraintNode::Check(n) => ConstraintNode::Check(self.transform_check_constraint(n)),
            ConstraintNode::ForeignKey(n) => ConstraintNode::ForeignKey(self.transform_foreign_key_constraint(n)),
        }
    }

    /// Rebuilds the `ColumnDefinitionNode` from its transformed children.
    fn transform_column_definition(&mut self, node: ColumnDefinitionNode) -> ColumnDefinitionNode {
        ColumnDefinitionNode {
            column: self.transform_column(node.column),
            data_type: self.transform_expression(node.data_type),
            references: node.references.map(|n| self.transform_references(n)),
            default_to: node.default_to.map(|n| self.transform_default_value(n)),
            check: node.check.map(|n| self.transform_check_constraint(n)),
            generated: node.generated.map(|n| self.transform_generated(n)),
            front_modifiers: node
                .front_modifiers
                .into_iter()
                .map(|n| self.transform_expression(n))
                .collect(),
            end_modifiers: node
                .end_modifiers
                .into_iter()
                .map(|n| self.transform_expression(n))
                .collect(),
            primary_key: node.primary_key,
            auto_increment: node.auto_increment,
            unique: node.unique,
            not_null: node.not_null,
            nulls_not_distinct: node.nulls_not_distinct,
            if_not_exists: node.if_not_exists,
            unsigned: node.unsigned,
        }
    }

    /// Rebuilds the `CreateTableNode` from its transformed children.
    fn transform_create_table(&mut self, node: CreateTableNode) -> CreateTableNode {
        CreateTableNode {
            table: self.transform_table(node.table),
            columns: node
                .columns
                .into_iter()
                .map(|n| self.transform_column_definition(n))
                .collect(),
            constraints: node
                .constraints
                .into_iter()
                .map(|n| self.transform_constraint(n))
                .collect(),
            front_modifiers: node
                .front_modifiers
                .into_iter()
                .map(|n| self.transform_expression(n))
                .collect(),
            end_modifiers: node
                .end_modifiers
                .into_iter()
                .map(|n| self.transform_expression(n))
                .collect(),
            select_query: node.select_query.map(|n| self.transform_expression(n)),
            temporary: node.temporary,
            if_not_exists: node.if_not_exists,
            on_commit: node.on_commit,
        }
    }

    /// Rebuilds the `DropTableNode` from its transformed children.
    fn transform_drop_table(&mut self, node: DropTableNode) -> DropTableNode {
        DropTableNode {
            table: self.transform_table(node.table),
            ..node
        }
    }

    /// Rebuilds the `AddColumnNode` from its transformed children.
    fn transform_add_column(&mut self, node: AddColumnNode) -> AddColumnNode {
        AddColumnNode {
            column: self.transform_column_definition(node.column),
        }
    }

    /// Rebuilds the `DropColumnNode` from its transformed children.
    fn transform_drop_column(&mut self, node: DropColumnNode) -> DropColumnNode {
        DropColumnNode {
            column: self.transform_column(node.column),
            if_exists: node.if_exists,
        }
    }

    /// Rebuilds the `RenameColumnNode` from its transformed children.
    fn transform_rename_column(&mut self, node: RenameColumnNode) -> RenameColumnNode {
        RenameColumnNode {
            column: self.transform_column(node.column),
            rename_to: self.transform_column(node.rename_to),
        }
    }

    /// Rebuilds the `AlterColumnNode` from its transformed children.
    fn transform_alter_column(&mut self, node: AlterColumnNode) -> AlterColumnNode {
        AlterColumnNode {
            column: self.transform_column(node.column),
            data_type: node.data_type.map(|n| self.transform_expression(n)),
            set_default: node.set_default.map(|n| self.transform_expression(n)),
            drop_default: node.drop_default,
            set_not_null: node.set_not_null,
            drop_not_null: node.drop_not_null,
        }
    }

    /// Rebuilds the `AddConstraintNode` from its transformed children.
    fn transform_add_constraint(&mut self, node: AddConstraintNode) -> AddConstraintNode {
        AddConstraintNode {
            constraint: self.transform_constraint(node.constraint),
        }
    }

    /// Rebuilds the `DropConstraintNode` from its transformed children.
    fn transform_drop_constraint(&mut self, node: DropConstraintNode) -> DropConstraintNode {
        DropConstraintNode {
            constraint_name: self.transform_identifier(node.constraint_name),
            ..node
        }
    }

    /// Rebuilds the `RenameConstraintNode` from its transformed children.
    fn transform_rename_constraint(&mut self, node: RenameConstraintNode) -> RenameConstraintNode {
        RenameConstraintNode {
            old_name: self.transform_identifier(node.old_name),
            new_name: self.transform_identifier(node.new_name),
        }
    }

    /// Rebuilds the `AlterTableNode` from its transformed children.
    fn transform_alter_table(&mut self, node: AlterTableNode) -> AlterTableNode {
        AlterTableNode {
            table: self.transform_table(node.table),
            rename_to: node.rename_to.map(|n| self.transform_table(n)),
            set_schema: node.set_schema.map(|n| self.transform_identifier(n)),
            column_alterations: node
                .column_alterations
                .into_iter()
                .map(|n| match n {
                    AlterTableColumnAlterationNode::AddColumn(n) => {
                        AlterTableColumnAlterationNode::AddColumn(Box::new(self.transform_add_column(*n)))
                    }
                    AlterTableColumnAlterationNode::DropColumn(n) => {
                        AlterTableColumnAlterationNode::DropColumn(self.transform_drop_column(n))
                    }
                    AlterTableColumnAlterationNode::RenameColumn(n) => {
                        AlterTableColumnAlterationNode::RenameColumn(self.transform_rename_column(n))
                    }
                    AlterTableColumnAlterationNode::AlterColumn(n) => {
                        AlterTableColumnAlterationNode::AlterColumn(self.transform_alter_column(n))
                    }
                    AlterTableColumnAlterationNode::ModifyColumn(n) => {
                        AlterTableColumnAlterationNode::ModifyColumn(Box::new(self.transform_modify_column(*n)))
                    }
                })
                .collect(),
            add_constraint: node.add_constraint.map(|n| self.transform_add_constraint(n)),
            drop_constraint: node.drop_constraint.map(|n| self.transform_drop_constraint(n)),
            rename_constraint: node.rename_constraint.map(|n| self.transform_rename_constraint(n)),
            add_index: node.add_index.map(|n| self.transform_add_index(n)),
        }
    }

    /// Rebuilds the `ModifyColumnNode` from its transformed children.
    fn transform_modify_column(&mut self, node: ModifyColumnNode) -> ModifyColumnNode {
        ModifyColumnNode {
            column: self.transform_column_definition(node.column),
        }
    }

    /// Rebuilds the `AddIndexNode` from its transformed children.
    fn transform_add_index(&mut self, node: AddIndexNode) -> AddIndexNode {
        AddIndexNode {
            name: self.transform_identifier(node.name),
            columns: node.columns.into_iter().map(|n| self.transform_expression(n)).collect(),
            unique: node.unique,
            using: node.using.map(|n| self.transform_raw(n)),
        }
    }

    /// Rebuilds the `OnDuplicateKeyNode` from its transformed children.
    fn transform_on_duplicate_key(&mut self, node: OnDuplicateKeyNode) -> OnDuplicateKeyNode {
        OnDuplicateKeyNode {
            updates: node
                .updates
                .into_iter()
                .map(|n| self.transform_column_update(n))
                .collect(),
        }
    }

    /// Rebuilds the `CreateIndexNode` from its transformed children.
    fn transform_create_index(&mut self, node: CreateIndexNode) -> CreateIndexNode {
        CreateIndexNode {
            name: self.transform_identifier(node.name),
            table: node.table.map(|n| self.transform_table(n)),
            columns: node.columns.into_iter().map(|n| self.transform_expression(n)).collect(),
            using: node.using.map(|n| self.transform_raw(n)),
            where_: node.where_.map(|n| self.transform_where(n)),
            unique: node.unique,
            if_not_exists: node.if_not_exists,
            nulls_not_distinct: node.nulls_not_distinct,
        }
    }

    /// Rebuilds the `DropIndexNode` from its transformed children.
    fn transform_drop_index(&mut self, node: DropIndexNode) -> DropIndexNode {
        DropIndexNode {
            name: self.transform_schemable_identifier(node.name),
            table: node.table.map(|n| self.transform_table(n)),
            if_exists: node.if_exists,
            cascade: node.cascade,
        }
    }
}

/// The default body of `transform_select_query`: the node rebuilt from its transformed children. A
/// crate-private function so a built-in plugin can post-process what the default builds.
pub(crate) fn select_query_children<T: OperationNodeTransformer + ?Sized>(
    t: &mut T,
    node: SelectQueryNode,
) -> SelectQueryNode {
    SelectQueryNode {
        with: node.with.map(|n| t.transform_with(n)),
        from: node.from.map(|n| t.transform_from(n)),
        distinct_on: node
            .distinct_on
            .into_iter()
            .map(|n| t.transform_expression(n))
            .collect(),
        front_modifiers: node
            .front_modifiers
            .into_iter()
            .map(|n| t.transform_select_modifier(n))
            .collect(),
        selections: node.selections.into_iter().map(|n| t.transform_selection(n)).collect(),
        joins: node.joins.into_iter().map(|n| t.transform_join(n)).collect(),
        group_by: node.group_by.map(|n| t.transform_group_by(n)),
        set_operations: node
            .set_operations
            .into_iter()
            .map(|n| t.transform_set_operation(n))
            .collect(),
        order_by: node.order_by.map(|n| t.transform_order_by(n)),
        where_: node.where_.map(|n| t.transform_where(n)),
        limit: node.limit.map(|n| t.transform_limit(n)),
        offset: node.offset.map(|n| t.transform_offset(n)),
        having: node.having.map(|n| t.transform_having(n)),
        end_modifiers: node
            .end_modifiers
            .into_iter()
            .map(|n| t.transform_select_modifier(n))
            .collect(),
        raw_end_modifiers: node
            .raw_end_modifiers
            .into_iter()
            .map(|n| t.transform_expression(n))
            .collect(),
        explain: node.explain.map(|n| t.transform_explain(n)),
    }
}

/// The default body of `transform_insert_query`: the node rebuilt from its transformed children. A
/// crate-private function so a built-in plugin can post-process what the default builds.
pub(crate) fn insert_query_children<T: OperationNodeTransformer + ?Sized>(
    t: &mut T,
    node: InsertQueryNode,
) -> InsertQueryNode {
    InsertQueryNode {
        with: node.with.map(|n| t.transform_with(n)),
        into: node.into.map(|n| t.transform_table(n)),
        columns: node.columns.into_iter().map(|n| t.transform_column(n)).collect(),
        values: node.values.map(|n| t.transform_values(n)),
        expression: node.expression.map(|n| t.transform_expression(n)),
        on_conflict: node.on_conflict.map(|n| t.transform_on_conflict(n)),
        on_duplicate_key: node.on_duplicate_key.map(|n| t.transform_on_duplicate_key(n)),
        or_action: node.or_action,
        ignore: node.ignore,
        replace: node.replace,
        returning: node.returning.map(|n| t.transform_returning(n)),
        default_values: node.default_values,
        end_modifiers: node
            .end_modifiers
            .into_iter()
            .map(|n| t.transform_expression(n))
            .collect(),
        explain: node.explain.map(|n| t.transform_explain(n)),
    }
}

/// The default body of `transform_update_query`: the node rebuilt from its transformed children. A
/// crate-private function so a built-in plugin can post-process what the default builds.
pub(crate) fn update_query_children<T: OperationNodeTransformer + ?Sized>(
    t: &mut T,
    node: UpdateQueryNode,
) -> UpdateQueryNode {
    UpdateQueryNode {
        with: node.with.map(|n| t.transform_with(n)),
        tables: node.tables.into_iter().map(|n| t.transform_expression(n)).collect(),
        from: node.from.map(|n| t.transform_from(n)),
        joins: node.joins.into_iter().map(|n| t.transform_join(n)).collect(),
        where_: node.where_.map(|n| t.transform_where(n)),
        updates: node.updates.into_iter().map(|n| t.transform_column_update(n)).collect(),
        returning: node.returning.map(|n| t.transform_returning(n)),
        order_by: node.order_by.map(|n| t.transform_order_by(n)),
        limit: node.limit.map(|n| t.transform_limit(n)),
        end_modifiers: node
            .end_modifiers
            .into_iter()
            .map(|n| t.transform_expression(n))
            .collect(),
        explain: node.explain.map(|n| t.transform_explain(n)),
    }
}

/// The default body of `transform_merge_query`: the node rebuilt from its transformed children. A
/// crate-private function so a built-in plugin can post-process what the default builds.
pub(crate) fn merge_query_children<T: OperationNodeTransformer + ?Sized>(
    t: &mut T,
    node: MergeQueryNode,
) -> MergeQueryNode {
    MergeQueryNode {
        with: node.with.map(|n| t.transform_with(n)),
        into: t.transform_expression(node.into),
        using: t.transform_join(node.using),
        whens: node.whens.into_iter().map(|n| t.transform_merge_when(n)).collect(),
        returning: node.returning.map(|n| t.transform_returning(n)),
    }
}

/// The default body of `transform_delete_query`: the node rebuilt from its transformed children. A
/// crate-private function so a built-in plugin can post-process what the default builds.
pub(crate) fn delete_query_children<T: OperationNodeTransformer + ?Sized>(
    t: &mut T,
    node: DeleteQueryNode,
) -> DeleteQueryNode {
    DeleteQueryNode {
        with: node.with.map(|n| t.transform_with(n)),
        from: t.transform_from(node.from),
        using: node.using.map(|n| t.transform_using(n)),
        joins: node.joins.into_iter().map(|n| t.transform_join(n)).collect(),
        where_: node.where_.map(|n| t.transform_where(n)),
        returning: node.returning.map(|n| t.transform_returning(n)),
        order_by: node.order_by.map(|n| t.transform_order_by(n)),
        limit: node.limit.map(|n| t.transform_limit(n)),
        end_modifiers: node
            .end_modifiers
            .into_iter()
            .map(|n| t.transform_expression(n))
            .collect(),
        explain: node.explain.map(|n| t.transform_explain(n)),
    }
}
