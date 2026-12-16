//! Mirrors Kysely's `operation-node/json-path-leg-node.ts`.

/// One step of a JSON path.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct JsonPathLegNode {
    /// Whether the step is an object member or an array position.
    pub kind: JsonPathLegKind,
    /// The member name, or the position as text (`0`, `-1`, `#-1`).
    pub value: String,
}

/// What a [`JsonPathLegNode`] selects.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JsonPathLegKind {
    /// `."name"`.
    Member,
    /// `[position]`.
    ArrayLocation,
}
