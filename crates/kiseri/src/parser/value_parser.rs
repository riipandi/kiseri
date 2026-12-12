//! Mirrors Kysely's `parser/value-parser.ts`.
//!
//! The Rust type of an operand picks the node, where Kysely inspects it at runtime: a value or a
//! list of values here, and an expression or a list of expressions as nodes already.

use crate::operation_node::{ExpressionNode, PrimitiveValueListNode, ValueListNode, ValueNode};
use crate::query_builder::SelectQueryBuilder;
use crate::{Error, Expression, Result, Value};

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

/// A value written into the SQL: numbers, booleans, and `null` only.
pub(crate) fn parse_safe_immediate_value(value: Value) -> Result<ExpressionNode> {
    match value {
        Value::Null | Value::Bool(_) | Value::I64(_) | Value::F64(_) => {
            Ok(ExpressionNode::Value(ValueNode { value, immediate: true }))
        }
        // Text, bytes, and the feature-gated variants have no safe literal form.
        _ => Err(Error::InvalidImmediateValue {
            value: format!("{value:?}"),
        }),
    }
}

/// What may stand on the right of a comparison, or as a value: a value, a list of values, an
/// optional value, an [`Expression`], or a subquery.
///
/// Values are always bound as parameters. A list becomes `(?, ?, ...)` and a `Vec<Expression>`
/// holds one expression per item. `None` binds `null`; the compiler turns `= null` into
/// `is null`. A `Vec<u8>` is a list of integers: bytes are written `Value::Bytes(bytes)`.
///
/// The feature types stand as operands too: `serde_json::Value` (`json`), `uuid::Uuid` (`uuid`),
/// and `jiff::civil::Date`, `Time`, `DateTime`, and `jiff::Timestamp` (`jiff`).
///
/// Since v0.1.0.
pub trait IntoOperand {
    /// Parses the operand into a node, or returns the error it carries.
    fn into_operand(self) -> Result<ExpressionNode>;
}

macro_rules! scalar_operands {
    ($($ty:ty),* $(,)?) => {$(
        impl IntoOperand for $ty {
            fn into_operand(self) -> Result<ExpressionNode> {
                Ok(parse_value(self))
            }
        }
    )*};
}

scalar_operands!(bool, i8, i16, i32, i64, isize, u8, u16, u32, f32, f64, &str, String, Value);

#[cfg(feature = "json")]
scalar_operands!(serde_json::Value);
#[cfg(feature = "uuid")]
scalar_operands!(uuid::Uuid);
#[cfg(feature = "jiff")]
scalar_operands!(jiff::civil::Date, jiff::civil::Time, jiff::civil::DateTime, jiff::Timestamp);

impl<T: Into<Value>> IntoOperand for Option<T> {
    fn into_operand(self) -> Result<ExpressionNode> {
        Ok(parse_value(self))
    }
}

impl<T: Into<Value>> IntoOperand for Vec<T> {
    fn into_operand(self) -> Result<ExpressionNode> {
        Ok(parse_value_list(self))
    }
}

impl<T: Into<Value>, const N: usize> IntoOperand for [T; N] {
    fn into_operand(self) -> Result<ExpressionNode> {
        Ok(parse_value_list(self))
    }
}

impl<T: Into<Value> + Clone> IntoOperand for &[T] {
    fn into_operand(self) -> Result<ExpressionNode> {
        Ok(parse_value_list(self.iter().cloned()))
    }
}

impl IntoOperand for Expression {
    fn into_operand(self) -> Result<ExpressionNode> {
        self.into_node()
    }
}

impl IntoOperand for Vec<Expression> {
    fn into_operand(self) -> Result<ExpressionNode> {
        let values = self.into_iter().map(Expression::into_node).collect::<Result<_>>()?;
        Ok(parse_value_expression_list(values))
    }
}

impl IntoOperand for SelectQueryBuilder {
    fn into_operand(self) -> Result<ExpressionNode> {
        self.into_node()
    }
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
