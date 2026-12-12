//! Mirrors Kysely's `parser/join-parser.ts`, for the three-argument form (`table`, `lhs`, `rhs`)
//! and the `on`-less form.

use super::binary_operation_parser::parse_referential_binary_operation;
use super::reference_parser::parse_string_reference;
use super::table_parser::parse_aliased_table;
use crate::Result;
use crate::operation_node::{ExpressionNode, JoinNode, JoinType, OnNode, Op};

/// `join table on lhs = rhs`; both columns are references.
pub(crate) fn parse_single_on_join(join_type: JoinType, table: &str, lhs: &str, rhs: &str) -> Result<JoinNode> {
    let table = parse_aliased_table(table)?;
    let on = parse_referential_binary_operation(
        ExpressionNode::Reference(parse_string_reference(lhs)?),
        Op::Eq,
        ExpressionNode::Reference(parse_string_reference(rhs)?),
    );
    Ok(JoinNode {
        join_type,
        table,
        on: Some(OnNode {
            on: ExpressionNode::BinaryOperation(on),
        }),
    })
}

/// `join table` with no condition.
pub(crate) fn parse_onless_join(join_type: JoinType, table: &str) -> Result<JoinNode> {
    Ok(JoinNode {
        join_type,
        table: parse_aliased_table(table)?,
        on: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Error;

    #[test]
    fn single_on_join_compares_two_references() {
        let join = parse_single_on_join(JoinType::LeftJoin, "house as h", "h.id", "w.house_id").unwrap();
        assert_eq!(join.join_type, JoinType::LeftJoin);
        let Some(OnNode {
            on: ExpressionNode::BinaryOperation(on),
        }) = join.on
        else {
            panic!("a join with columns has an on condition");
        };
        assert_eq!(on.operator.operator, Op::Eq);
        assert!(matches!(*on.left_operand, ExpressionNode::Reference(_)));
        assert!(matches!(*on.right_operand, ExpressionNode::Reference(_)));
    }

    #[test]
    fn onless_join_has_no_condition() {
        assert_eq!(parse_onless_join(JoinType::CrossJoin, "house").unwrap().on, None);
    }

    #[test]
    fn rejects_malformed_input() {
        let invalid = |reference: &str| Error::InvalidReference {
            reference: reference.to_owned(),
        };
        assert_eq!(
            parse_single_on_join(JoinType::InnerJoin, "a.b.c", "x", "y"),
            Err(invalid("a.b.c"))
        );
        assert_eq!(
            parse_single_on_join(JoinType::InnerJoin, "house", "a.b.c.d", "y"),
            Err(invalid("a.b.c.d"))
        );
        assert_eq!(parse_onless_join(JoinType::CrossJoin, ""), Err(invalid("")));
    }
}
