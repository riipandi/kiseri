//! Mirrors Kysely's `operation-node/values-node.ts`.

use super::{PrimitiveValueListNode, ValueListNode};

/// The rows of an `insert`.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct ValuesNode {
    /// One item per row.
    pub values: Vec<ValuesItemNode>,
}

/// One row of an insert.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub enum ValuesItemNode {
    /// A row of expressions.
    ValueList(ValueListNode),
    /// A row of plain values.
    PrimitiveValueList(PrimitiveValueListNode),
}
