//! Mirrors Kysely's `parser/binary-operation-parser.ts`.
//!
//! Operator text parses through [`Op`]'s `FromStr`; the operands arrive as nodes already.

use crate::Value;
use crate::operation_node::{BinaryOperationNode, ExpressionNode, Op, OperatorNode};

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
    use crate::operation_node::{RawNode, ValueNode};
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
        assert_eq!(">=".parse(), Ok(Op::Gte));
        assert_eq!("not in".parse(), Ok(Op::NotIn));
        assert_eq!("is not".parse(), Ok(Op::IsNot));
        assert_eq!("||".parse(), Ok(Op::Concat));
        assert_eq!("-".parse(), Ok(Op::Minus));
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
        ];
        for input in cases {
            assert_eq!(
                input.parse::<Op>(),
                Err(Error::InvalidOperator {
                    operator: input.to_owned()
                }),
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
        ];
        for (op, spelling) in cases {
            assert_eq!(op.to_string(), spelling);
        }
    }

    #[test]
    fn custom_operator_carries_raw_sql() {
        let op = Op::Custom(RawNode {
            sql_fragments: vec!["@@@".into()],
            parameters: vec![],
        });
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
