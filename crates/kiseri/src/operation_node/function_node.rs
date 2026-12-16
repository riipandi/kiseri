//! Mirrors Kysely's `operation-node/function-node.ts`.

use super::ExpressionNode;

/// A function call, `name(arguments)`.
///
/// The name is written as it is, unquoted. The compiler accepts `name` or `schema.name` made of
/// letters, digits, and underscores, and returns [`Error::InvalidFunctionName`](crate::Error) for
/// anything else.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct FunctionNode {
    /// The function name.
    pub func: String,
    /// The arguments, in order.
    pub arguments: Vec<ExpressionNode>,
}
