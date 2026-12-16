//! Stands for the places where Kysely's nodes hold a plain `OperationNode`.

use super::{
    AggregateFunctionNode, AliasNode, AndNode, BinaryOperationNode, CaseNode, CastNode, ColumnNode, DataTypeNode,
    DefaultInsertValueNode, FunctionNode, IdentifierNode, JsonReferenceNode, OrNode, OrderByItemNode, ParensNode,
    PrimitiveValueListNode, RawNode, ReferenceNode, SelectAllNode, SelectQueryNode, TableNode, UnaryOperationNode,
    ValueListNode, ValueNode,
};

/// Any node that can stand where Kysely accepts an operation node inside a query: a condition, operand, table, or value.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub enum ExpressionNode {
    /// An aliased expression.
    Alias(AliasNode),
    /// Two conditions joined by `and`.
    And(AndNode),
    /// Two conditions joined by `or`.
    Or(OrNode),
    /// A parenthesized expression.
    Parens(ParensNode),
    /// A binary operation.
    BinaryOperation(BinaryOperationNode),
    /// A unary operation.
    UnaryOperation(UnaryOperationNode),
    /// A single value.
    Value(ValueNode),
    /// A parenthesized list of expressions.
    ValueList(ValueListNode),
    /// A parenthesized list of plain values.
    PrimitiveValueList(PrimitiveValueListNode),
    /// A column reference.
    Reference(ReferenceNode),
    /// A bare column name.
    Column(ColumnNode),
    /// A quoted name.
    Identifier(IdentifierNode),
    /// A table name.
    Table(TableNode),
    /// The `*` selection.
    SelectAll(SelectAllNode),
    /// The `default` keyword.
    DefaultInsertValue(DefaultInsertValueNode),
    /// Raw SQL.
    Raw(RawNode),
    /// A subquery.
    SelectQuery(Box<SelectQueryNode>),
    /// A column data type.
    DataType(DataTypeNode),
    /// A `cast(expression as data_type)`.
    Cast(CastNode),
    /// A function call.
    Function(FunctionNode),
    /// An aggregate function call with its modifiers.
    AggregateFunction(Box<AggregateFunctionNode>),
    /// A `case` expression.
    Case(Box<CaseNode>),
    /// A sort key with its direction, as in an index column.
    OrderByItem(Box<OrderByItemNode>),
    /// A JSON column read through a path or an operator chain.
    JsonReference(Box<JsonReferenceNode>),
}
