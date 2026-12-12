//! Mirrors Kysely's `parser/value-parser.ts`.
//!
//! The Rust type of an operand picks the node, where Kysely inspects it at runtime: a value or a
//! list of values here, and an expression or a list of expressions as nodes already.

use crate::Value;
use crate::operation_node::{ExpressionNode, PrimitiveValueListNode, ValueListNode, ValueNode};

/// One value, bound as a parameter. `None` becomes [`Value::Null`], still bound as written.
pub(crate) fn parse_value(value: impl Into<Value>) -> ExpressionNode {
    ExpressionNode::Value(ValueNode {
        value: value.into(),
        immediate: false,
    })
}

/// A parenthesized list of plain values, each bound as a parameter. Kysely emits `in ()` for an
/// empty list; the node keeps it empty and the compiler decides what to write.
pub(crate) fn parse_value_list<V: Into<Value>>(values: impl IntoIterator<Item = V>) -> ExpressionNode {
    ExpressionNode::PrimitiveValueList(PrimitiveValueListNode {
        values: values.into_iter().map(Into::into).collect(),
    })
}

/// A parenthesized list of expressions, used when any item is not a plain value.
pub(crate) fn parse_value_expression_list(values: Vec<ExpressionNode>) -> ExpressionNode {
    ExpressionNode::ValueList(ValueListNode { values })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_stay_bound_and_unrewritten() {
        let cases = [
            (Value::I64(11), Value::I64(11)),
            (Value::from("Hermione"), Value::Text("Hermione".into())),
            (Value::from(true), Value::Bool(true)),
            (Value::from(Some(7_u8)), Value::I64(7)),
            (Value::from(None::<i32>), Value::Null),
        ];
        for (input, expected) in cases {
            assert_eq!(
                parse_value(input),
                ExpressionNode::Value(ValueNode {
                    value: expected,
                    immediate: false
                })
            );
        }
        assert_eq!(
            parse_value(None::<&str>),
            ExpressionNode::Value(ValueNode {
                value: Value::Null,
                immediate: false
            })
        );
    }

    #[test]
    fn lists_of_values_are_primitive_lists() {
        assert_eq!(
            parse_value_list(["Harry", "Hermione"]),
            ExpressionNode::PrimitiveValueList(PrimitiveValueListNode {
                values: vec![Value::Text("Harry".into()), Value::Text("Hermione".into())],
            })
        );
        assert_eq!(
            parse_value_list(Vec::<i64>::new()),
            ExpressionNode::PrimitiveValueList(PrimitiveValueListNode { values: vec![] })
        );
    }

    #[test]
    fn lists_of_expressions_are_value_lists() {
        let items = vec![parse_value(1_i64), parse_value("Gryffindor")];
        assert_eq!(
            parse_value_expression_list(items.clone()),
            ExpressionNode::ValueList(ValueListNode { values: items })
        );
    }
}
