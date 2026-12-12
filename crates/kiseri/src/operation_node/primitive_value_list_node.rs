//! Mirrors Kysely's `operation-node/primitive-value-list-node.ts`.

use crate::value::Value;

/// A parenthesized list of plain values, each bound as a parameter.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct PrimitiveValueListNode {
    /// The list items.
    pub values: Vec<Value>,
}
