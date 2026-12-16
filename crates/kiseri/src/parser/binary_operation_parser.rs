//! Mirrors Kysely's `parser/binary-operation-parser.ts`.
//!
//! Operator text parses through [`Op`]'s `FromStr`; the operands arrive as nodes already.

use super::reference_parser::IntoReference;
use super::value_parser::IntoOperand;
use crate::operation_node::{
    AndNode, BinaryOperationNode, ExpressionNode, Op, OperatorNode, OrNode, ParensNode, ValueNode,
};
use crate::table::{ComparableWith, OperandFor};
use crate::{Error, Result, Value};

/// An operator argument: an [`Op`] or its SQL spelling. An unknown spelling is an
/// [`Error::InvalidOperator`].
pub(crate) fn parse_op(operator: impl TryInto<Op, Error: Into<Error>>) -> Result<Op> {
    operator.try_into().map_err(Into::into)
}

/// `left operator right` with `right` read as a value, a list, or an expression.
pub(crate) fn parse_value_comparison(
    left: impl IntoReference,
    operator: impl TryInto<Op, Error: Into<Error>>,
    right: impl IntoOperand,
) -> Result<ExpressionNode> {
    let (left, operator, right) = (left.into_reference()?, parse_op(operator)?, right.into_operand()?);
    Ok(ExpressionNode::BinaryOperation(parse_value_binary_operation(
        left, operator, right,
    )))
}

/// [`parse_value_comparison`] with `right` held to the value type of `left`.
pub(crate) fn parse_typed_value_comparison<L: IntoReference>(
    left: L,
    operator: impl TryInto<Op, Error: Into<Error>>,
    right: impl OperandFor<L::Operand>,
) -> Result<ExpressionNode> {
    let (left, operator, right) = (left.into_reference()?, parse_op(operator)?, right.into_operand_for()?);
    Ok(ExpressionNode::BinaryOperation(parse_value_binary_operation(
        left, operator, right,
    )))
}

/// `left operator right` with `right` read as a column or an expression.
pub(crate) fn parse_referential_comparison(
    left: impl IntoReference,
    operator: impl TryInto<Op, Error: Into<Error>>,
    right: impl IntoReference,
) -> Result<ExpressionNode> {
    let (left, operator, right) = (left.into_reference()?, parse_op(operator)?, right.into_reference()?);
    Ok(ExpressionNode::BinaryOperation(parse_referential_binary_operation(
        left, operator, right,
    )))
}

/// [`parse_referential_comparison`] with value types that can meet.
pub(crate) fn parse_typed_referential_comparison<L: IntoReference, R: IntoReference>(
    left: L,
    operator: impl TryInto<Op, Error: Into<Error>>,
    right: R,
) -> Result<ExpressionNode>
where
    R::Operand: ComparableWith<L::Operand>,
{
    parse_referential_comparison(left, operator, right)
}

/// Joins conditions with `and` or `or`, in parentheses when there is more than one. An empty
/// list is `1 = 1` for `and` and `1 = 0` for `or`, so it keeps its meaning of "no restriction"
/// and "nothing matches".
pub(crate) fn parse_filter_list(list: Vec<ExpressionNode>, combinator: Combinator) -> ExpressionNode {
    let count = list.len();
    let mut nodes = list.into_iter();
    let Some(first) = nodes.next() else {
        let immediate = |value: i64| {
            Box::new(ExpressionNode::Value(ValueNode {
                value: Value::I64(value),
                immediate: true,
            }))
        };
        return ExpressionNode::BinaryOperation(BinaryOperationNode {
            left_operand: immediate(1),
            operator: OperatorNode { operator: Op::Eq },
            right_operand: immediate(match combinator {
                Combinator::And => 1,
                Combinator::Or => 0,
            }),
        });
    };
    let combined = nodes.fold(first, |left, right| {
        let (left, right) = (Box::new(left), Box::new(right));
        match combinator {
            Combinator::And => ExpressionNode::And(AndNode { left, right }),
            Combinator::Or => ExpressionNode::Or(OrNode { left, right }),
        }
    });
    if count > 1 {
        ExpressionNode::Parens(ParensNode {
            node: Box::new(combined),
        })
    } else {
        combined
    }
}

/// How [`parse_filter_list`] joins its conditions.
#[derive(Clone, Copy)]
pub(crate) enum Combinator {
    And,
    Or,
}

/// Adds `next` to an existing condition with `and`, as repeated `where` calls do.
pub(crate) fn and_condition(existing: Option<ExpressionNode>, next: ExpressionNode) -> ExpressionNode {
    match existing {
        Some(left) => ExpressionNode::And(AndNode {
            left: Box::new(left),
            right: Box::new(next),
        }),
        None => next,
    }
}

/// `left operator right` where `right` holds values.
///
/// As in Kysely, a `null` or boolean after `is` or `is not` is written into the SQL instead of
/// bound, because `is $1` is not valid SQL. `= null` is left as written.
pub(crate) fn parse_value_binary_operation(
    left: ExpressionNode,
    operator: Op,
    mut right: ExpressionNode,
) -> BinaryOperationNode {
    if matches!(operator, Op::Is | Op::IsNot)
        && let ExpressionNode::Value(node) = &mut right
        && matches!(node.value, Value::Null | Value::Bool(_))
    {
        node.immediate = true;
    }
    parse_referential_binary_operation(left, operator, right)
}

/// `left operator right` where `right` is a column or another expression.
pub(crate) fn parse_referential_binary_operation(
    left: ExpressionNode,
    operator: Op,
    right: ExpressionNode,
) -> BinaryOperationNode {
    BinaryOperationNode {
        left_operand: Box::new(left),
        operator: OperatorNode { operator },
        right_operand: Box::new(right),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Error;
    use crate::operation_node::ValueNode;
    use crate::parser::value_parser::parse_value;

    #[test]
    fn parses_every_binary_operator_spelling() {
        let spellings = [
            "=",
            "==",
            "!=",
            "<>",
            ">",
            ">=",
            "<",
            "<=",
            "in",
            "not in",
            "is",
            "is not",
            "like",
            "not like",
            "match",
            "ilike",
            "not ilike",
            "@>",
            "<@",
            "^@",
            "&&",
            "?",
            "?&",
            "?|",
            "!<",
            "!>",
            "<=>",
            "!~",
            "~",
            "~*",
            "!~*",
            "@@",
            "@@@",
            "!!",
            "<->",
            "regexp",
            "is distinct from",
            "is not distinct from",
            "+",
            "-",
            "*",
            "/",
            "%",
            "^",
            "&",
            "|",
            "#",
            "<<",
            ">>",
            "||",
        ];
        for spelling in spellings {
            let op: Op = spelling.parse().unwrap_or_else(|e| panic!("{spelling:?}: {e}"));
            assert_eq!(op.to_string(), spelling);
            assert_eq!(op.as_str(), Some(spelling));
        }
    }

    #[test]
    fn named_variants_match_their_spelling() {
        assert_eq!(">=".parse::<Op>().unwrap(), Op::Gte);
        assert_eq!("not in".parse::<Op>().unwrap(), Op::NotIn);
        assert_eq!("is not".parse::<Op>().unwrap(), Op::IsNot);
        assert_eq!("||".parse::<Op>().unwrap(), Op::Concat);
        assert_eq!("-".parse::<Op>().unwrap(), Op::Minus);
    }

    #[test]
    fn rejects_text_outside_the_binary_list() {
        // Kysely matches spellings exactly; unary and JSON operators are not binary operators.
        let cases = [
            "lke",
            "",
            " ",
            "LIKE",
            "Is Not",
            "is  not",
            " =",
            "= ",
            "not",
            "exists",
            "not exists",
            "->",
            "->>",
            "between",
            "between symmetric",
        ];
        for input in cases {
            assert!(
                matches!(input.parse::<Op>(), Err(Error::InvalidOperator { operator }) if operator == input),
                "input {input:?}"
            );
        }
    }

    #[test]
    fn unary_and_json_operators_display_their_spelling() {
        let cases = [
            (Op::Not, "not"),
            (Op::Exists, "exists"),
            (Op::NotExists, "not exists"),
            (Op::Minus, "-"),
            (Op::Arrow, "->"),
            (Op::ArrowText, "->>"),
            (Op::Between, "between"),
            (Op::BetweenSymmetric, "between symmetric"),
        ];
        for (op, spelling) in cases {
            assert_eq!(op.to_string(), spelling);
        }
    }

    #[test]
    fn custom_operator_carries_raw_sql() {
        let op = Op::custom("@@@");
        assert_eq!(op.to_string(), "@@@");
        assert_eq!(op.as_str(), None);
    }

    fn column(name: &str) -> ExpressionNode {
        ExpressionNode::Reference(
            crate::parser::reference_parser::parse_string_reference(name).expect("valid reference"),
        )
    }

    #[test]
    fn is_null_and_is_bool_are_immediate() {
        let cases = [
            (Op::Is, Value::Null, true),
            (Op::IsNot, Value::Null, true),
            (Op::Is, Value::Bool(true), true),
            (Op::IsNot, Value::Bool(false), true),
            // Everything else stays a bound parameter, including `= null`.
            (Op::Eq, Value::Null, false),
            (Op::Is, Value::I64(1), false),
            (Op::Is, Value::Text("Harry".into()), false),
        ];
        for (operator, value, immediate) in cases {
            let node =
                parse_value_binary_operation(column("wizard.house_id"), operator.clone(), parse_value(value.clone()));
            assert_eq!(
                *node.right_operand,
                ExpressionNode::Value(ValueNode {
                    value: value.clone(),
                    immediate
                }),
                "{operator} {value:?}"
            );
            assert_eq!(node.operator, OperatorNode { operator });
        }
    }

    #[test]
    fn referential_operation_leaves_the_right_side_alone() {
        let node = parse_referential_binary_operation(column("w.house_id"), Op::Eq, column("h.id"));
        assert_eq!(*node.left_operand, column("w.house_id"));
        assert_eq!(*node.right_operand, column("h.id"));
    }
}
