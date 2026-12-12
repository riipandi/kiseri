//! Mirrors Kysely's `parser/order-by-parser.ts`.
//!
//! Kysely's deprecated `"column desc"` string form is not ported: it logs a deprecation warning
//! and is slated for removal.

use super::reference_parser::IntoReference;
use crate::operation_node::{ExpressionNode, OrderByItemNode, RawNode};
use crate::{Error, Result};

/// The sort direction of an order-by item; `"asc"` and `"desc"` convert to it.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderByDirection {
    /// `asc`.
    Asc,
    /// `desc`.
    Desc,
}

impl TryFrom<&str> for OrderByDirection {
    type Error = Error;

    fn try_from(text: &str) -> Result<Self> {
        match text {
            "asc" => Ok(Self::Asc),
            "desc" => Ok(Self::Desc),
            _ => Err(Error::InvalidOrderDirection {
                direction: text.to_owned(),
            }),
        }
    }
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

/// What `order_by` accepts: a column or expression, or a pair of one and a direction.
///
/// `"first_name"` sorts in the database's default order, and `("first_name", "desc")` or
/// `("first_name", OrderByDirection::Desc)` sets the direction. A direction string other than
/// `"asc"` or `"desc"` is an error that `compile()` returns.
///
/// Since v0.1.0.
pub trait IntoOrderBy {
    /// Parses the sort key into a node, or returns the error it carries.
    fn into_order_by(self) -> Result<OrderByItemNode>;
}

impl<R: IntoReference> IntoOrderBy for R {
    fn into_order_by(self) -> Result<OrderByItemNode> {
        Ok(parse_order_by_item(self.into_reference()?, None))
    }
}

impl<R: IntoReference, D: TryInto<OrderByDirection, Error: Into<Error>>> IntoOrderBy for (R, D) {
    fn into_order_by(self) -> Result<OrderByItemNode> {
        let (expression, direction) = self;
        let expression = expression.into_reference()?;
        let direction = direction.try_into().map_err(Into::into)?;
        Ok(parse_order_by_item(expression, Some(direction)))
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
