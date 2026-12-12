//! Mirrors Kysely's `operation-node/value-node.ts`.

use crate::value::Value;

/// A single value.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct ValueNode {
    /// The value.
    pub value: Value,
    /// Whether the compiler writes the value into the SQL instead of binding it.
    pub immediate: bool,
}
