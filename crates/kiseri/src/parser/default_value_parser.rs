//! Mirrors Kysely's `parser/default-value-parser.ts`.

use super::value_parser::IntoOperand;
use crate::operation_node::{ExpressionNode, ValueNode};
use crate::{Error, Result};

/// A column default: a value is written into the SQL, since DDL takes no parameters; an
/// expression stays as it is.
///
/// A list of plain values has no inline form and is an
/// [`Error::InvalidImmediateValue`].
pub(crate) fn parse_default_value(value: impl IntoOperand) -> Result<ExpressionNode> {
    match value.into_operand()? {
        ExpressionNode::Value(ValueNode { value, .. }) => {
            Ok(ExpressionNode::Value(ValueNode { value, immediate: true }))
        }
        ExpressionNode::PrimitiveValueList(list) => Err(Error::InvalidImmediateValue {
            value: format!("{:?}", list.values),
        }),
        node => Ok(node),
    }
}
