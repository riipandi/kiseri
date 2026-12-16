//! Mirrors Kysely's `operation-node/json-path-node.ts`.

use super::{JsonPathLegNode, OperatorNode};

/// A JSON path string: `'$."a"[0]'`, after an optional operator.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct JsonPathNode {
    /// The `->` or `->>` written before the path.
    pub in_operator: Option<OperatorNode>,
    /// The steps after `$`.
    pub path_legs: Vec<JsonPathLegNode>,
}
