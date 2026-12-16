//! Mirrors Kysely's `parser/join-parser.ts`, for the three-argument form (`table`, `lhs`, `rhs`)
//! and the `on`-less form.

use super::binary_operation_parser::parse_referential_binary_operation;
use super::reference_parser::IntoReference;
use super::table_parser::IntoTable;
use crate::Result;
use crate::operation_node::{ExpressionNode, JoinNode, JoinType, OnNode, Op};
use crate::table::ComparableWith;

/// `join table on lhs = rhs`; both columns are references whose value types are comparable.
pub(crate) fn parse_single_on_join<L: IntoReference, R: IntoReference>(
    join_type: JoinType,
    table: impl IntoTable,
    lhs: L,
    rhs: R,
) -> Result<JoinNode>
where
    R::Operand: ComparableWith<L::Operand>,
{
    let table = table.into_table()?;
    let on = parse_referential_binary_operation(lhs.into_reference()?, Op::Eq, rhs.into_reference()?);
    Ok(JoinNode {
        join_type,
        table,
        on: Some(OnNode {
            on: ExpressionNode::BinaryOperation(on),
        }),
    })
}

/// `join table` with no condition.
pub(crate) fn parse_onless_join(join_type: JoinType, table: impl IntoTable) -> Result<JoinNode> {
    Ok(JoinNode {
        join_type,
        table: table.into_table()?,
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
        let invalid = |result: Result<_>, bad: &str| matches!(result, Err(Error::InvalidReference { reference }) if reference == bad);
        assert!(invalid(parse_single_on_join(JoinType::InnerJoin, "a.b.c", "x", "y"), "a.b.c"));
        assert!(invalid(
            parse_single_on_join(JoinType::InnerJoin, "house", "a.b.c.d", "y"),
            "a.b.c.d"
        ));
        assert!(invalid(parse_onless_join(JoinType::CrossJoin, ""), ""));
    }
}
