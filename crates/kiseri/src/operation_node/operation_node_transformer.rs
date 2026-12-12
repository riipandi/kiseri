//! Mirrors Kysely's `operation-node/operation-node-transformer.ts`.

use super::{
    AliasNode, AndNode, BinaryOperationNode, ColumnNode, ColumnUpdateNode, DefaultInsertValueNode, DeleteQueryNode,
    ExpressionNode, FromNode, GroupByItemNode, GroupByNode, HavingNode, IdentifierNode, InsertQueryNode, JoinNode,
    LimitNode, OffsetNode, OnNode, Op, OperatorNode, OrNode, OrderByItemNode, OrderByNode, ParensNode,
    PrimitiveValueListNode, RawNode, ReferenceColumn, ReferenceNode, ReturningNode, RootNode, SchemableIdentifierNode,
    SelectAllNode, SelectModifierNode, SelectQueryNode, SelectionNode, SelectionNodeChild, TableNode,
    UnaryOperationNode, UpdateQueryNode, ValueListNode, ValueNode, ValuesItemNode, ValuesNode, WhereNode,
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
            RootNode::Raw(n) => RootNode::Raw(self.transform_raw(n)),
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
        }
    }

    /// Rebuilds the `SelectQueryNode` from its transformed children.
    fn transform_select_query(&mut self, node: SelectQueryNode) -> SelectQueryNode {
        SelectQueryNode {
            from: node.from.map(|n| self.transform_from(n)),
            front_modifiers: node
                .front_modifiers
                .into_iter()
                .map(|n| self.transform_select_modifier(n))
                .collect(),
            selections: node
                .selections
                .into_iter()
                .map(|n| self.transform_selection(n))
                .collect(),
            joins: node.joins.into_iter().map(|n| self.transform_join(n)).collect(),
            group_by: node.group_by.map(|n| self.transform_group_by(n)),
            order_by: node.order_by.map(|n| self.transform_order_by(n)),
            where_: node.where_.map(|n| self.transform_where(n)),
            limit: node.limit.map(|n| self.transform_limit(n)),
            offset: node.offset.map(|n| self.transform_offset(n)),
            having: node.having.map(|n| self.transform_having(n)),
        }
    }

    /// Rebuilds the `InsertQueryNode` from its transformed children.
    fn transform_insert_query(&mut self, node: InsertQueryNode) -> InsertQueryNode {
        InsertQueryNode {
            into: node.into.map(|n| self.transform_table(n)),
            columns: node.columns.into_iter().map(|n| self.transform_column(n)).collect(),
            values: node.values.map(|n| self.transform_values(n)),
            returning: node.returning.map(|n| self.transform_returning(n)),
            default_values: node.default_values,
        }
    }

    /// Rebuilds the `UpdateQueryNode` from its transformed children.
    fn transform_update_query(&mut self, node: UpdateQueryNode) -> UpdateQueryNode {
        UpdateQueryNode {
            table: node.table.map(|n| self.transform_expression(n)),
            where_: node.where_.map(|n| self.transform_where(n)),
            updates: node
                .updates
                .into_iter()
                .map(|n| self.transform_column_update(n))
                .collect(),
            returning: node.returning.map(|n| self.transform_returning(n)),
        }
    }

    /// Rebuilds the `DeleteQueryNode` from its transformed children.
    fn transform_delete_query(&mut self, node: DeleteQueryNode) -> DeleteQueryNode {
        DeleteQueryNode {
            from: self.transform_from(node.from),
            where_: node.where_.map(|n| self.transform_where(n)),
            returning: node.returning.map(|n| self.transform_returning(n)),
        }
    }

    /// Rebuilds the `RawNode` from its transformed children.
    fn transform_raw(&mut self, node: RawNode) -> RawNode {
        RawNode {
            sql_fragments: node.sql_fragments,
            parameters: node
                .parameters
                .into_iter()
                .map(|n| self.transform_expression(n))
                .collect(),
        }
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

    /// Rebuilds the `ParensNode` from its transformed children.
    fn transform_parens(&mut self, node: ParensNode) -> ParensNode {
        ParensNode {
            node: Box::new(self.transform_expression(*node.node)),
        }
    }

    /// Rebuilds the `FromNode` from its transformed children.
    fn transform_from(&mut self, node: FromNode) -> FromNode {
        FromNode {
            froms: node.froms.into_iter().map(|n| self.transform_expression(n)).collect(),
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
}
