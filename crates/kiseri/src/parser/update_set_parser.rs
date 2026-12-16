//! Mirrors Kysely's `parser/update-set-parser.ts`, for the one-column form.

use super::reference_parser::IntoReference;
use super::reference_parser::parse_column_name;
use super::value_parser::parse_value;
use crate::operation_node::ColumnUpdateNode;
use crate::operation_node::{ExpressionNode, ReferenceColumn, ReferenceNode};
use crate::table::OperandFor;
use crate::{Expression, Result, Value};

/// One `column = value` assignment, with `value` held to the value type of `column`.
pub(crate) fn parse_update<C: IntoReference>(
    column: C,
    value: impl OperandFor<C::Operand>,
) -> Result<ColumnUpdateNode> {
    Ok(ColumnUpdateNode {
        column: column.into_bare_reference()?,
        value: value.into_operand_for()?,
    })
}

/// One `column = <expression>` assignment; an expression fits a column of any value type.
pub(crate) fn parse_expression_update(column: impl IntoReference, value: Expression) -> Result<ColumnUpdateNode> {
    Ok(ColumnUpdateNode {
        column: column.into_bare_reference()?,
        value: value.into_node()?,
    })
}

/// What `set_from` reads: the assignments a patch struct stands for, such as the
/// `<Name>Patch` that `#[derive(Table)]` writes.
///
/// Since v0.1.0.
pub trait IntoAssignments {
    /// The `(column, value)` pairs to set; a column the patch leaves out is not touched.
    fn into_assignments(self) -> Vec<(String, Value)>;
}

/// One `column = value` assignment for a column that is a bare name, taken as written.
pub(crate) fn parse_named_update(column: &str, value: Value) -> ColumnUpdateNode {
    ColumnUpdateNode {
        column: ExpressionNode::Reference(ReferenceNode {
            column: ReferenceColumn::Column(parse_column_name(column)),
            table: None,
        }),
        value: parse_value(value),
    }
}
