//! Mirrors Kysely's `operation-node/case-node.ts`.

use super::{ExpressionNode, WhenNode};

/// A `case` expression, `case [value] when .. then .. [else ..] end`.
///
/// A case with no `when` has no valid SQL, and the compiler returns
/// [`Error::InvalidCase`](crate::Error) for it.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct CaseNode {
    /// The value every `when` is compared with, in the `case value when ..` form.
    pub value: Option<Box<ExpressionNode>>,
    /// The `when` branches, in order.
    pub when: Vec<WhenNode>,
    /// The `else` result.
    pub else_: Option<Box<ExpressionNode>>,
    /// Whether the expression ends with `end case`, the statement form some databases use,
    /// instead of `end`.
    pub is_statement: bool,
}
