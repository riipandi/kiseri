//! Mirrors Kysely's `parser/update-set-parser.ts`, for the one-column form.

use super::reference_parser::IntoReference;
use super::value_parser::IntoOperand;
use crate::Result;
use crate::operation_node::ColumnUpdateNode;

/// One `column = value` assignment.
pub(crate) fn parse_update(column: impl IntoReference, value: impl IntoOperand) -> Result<ColumnUpdateNode> {
    Ok(ColumnUpdateNode {
        column: column.into_reference()?,
        value: value.into_operand()?,
    })
}
