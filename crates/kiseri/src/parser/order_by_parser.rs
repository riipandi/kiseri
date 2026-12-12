//! Mirrors Kysely's `parser/order-by-parser.ts`.
//!
//! Kysely's deprecated `"column desc"` string form is not ported: it logs a deprecation warning
//! and is slated for removal.

use crate::operation_node::{ExpressionNode, OrderByItemNode, RawNode};

/// The sort direction of an order-by item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OrderByDirection {
    /// `asc`.
    Asc,
    /// `desc`.
    Desc,
}

impl OrderByDirection {
    /// Kysely keeps the direction as raw SQL text.
    fn to_raw_node(self) -> RawNode {
        let sql = match self {
            Self::Asc => "asc",
            Self::Desc => "desc",
        };
        RawNode {
            sql_fragments: vec![sql.to_owned()],
            parameters: vec![],
        }
    }
}

/// One sort key; without a direction the database default applies.
pub(crate) fn parse_order_by_item(expression: ExpressionNode, direction: Option<OrderByDirection>) -> OrderByItemNode {
    OrderByItemNode {
        order_by: expression,
        direction: direction.map(OrderByDirection::to_raw_node),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::reference_parser::parse_string_reference;

    #[test]
    fn direction_becomes_raw_sql() {
        let expression = ExpressionNode::Reference(parse_string_reference("w.last_name").expect("valid reference"));
        let raw = |sql: &str| RawNode {
            sql_fragments: vec![sql.into()],
            parameters: vec![],
        };
        let cases = [
            (Some(OrderByDirection::Asc), Some(raw("asc"))),
            (Some(OrderByDirection::Desc), Some(raw("desc"))),
            (None, None),
        ];
        for (direction, expected) in cases {
            let item = parse_order_by_item(expression.clone(), direction);
            assert_eq!(item.order_by, expression);
            assert_eq!(item.direction, expected);
        }
    }
}
