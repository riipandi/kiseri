//! Mirrors Kysely's `operation-node/default-value-node.ts`.

use super::ExpressionNode;

/// The `default` clause of a column.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct DefaultValueNode {
    /// The value or expression; a value is written into the SQL, not bound.
    pub default_value: ExpressionNode,
}
