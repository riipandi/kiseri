//! Mirrors Kysely's `parser/update-set-parser.ts`, for the one-column form.

use super::reference_parser::IntoReference;
use crate::operation_node::ColumnUpdateNode;
use crate::table::OperandFor;
use crate::{Expression, Result};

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
