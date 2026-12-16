//! Mirrors Kysely's `operation-node/json-reference-node.ts`.

use super::{JsonOperatorChainNode, JsonPathNode, ReferenceNode};

/// A column read through a JSON traversal: `"profile"->'auth'->>'roles'` or
/// `"profile"->>'$."auth"."roles"'`.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct JsonReferenceNode {
    /// The JSON column.
    pub reference: ReferenceNode,
    /// How the column is traversed.
    pub traversal: JsonTraversal,
}

/// The two ways to write a traversal.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub enum JsonTraversal {
    /// One path string: `->>'$."a"[0]'`.
    Path(JsonPathNode),
    /// One operator per step: `->'a'->>0`.
    OperatorChain(JsonOperatorChainNode),
}
