//! Mirrors Kysely's `operation-node/schemable-identifier-node.ts`.

use super::IdentifierNode;

/// A name with an optional schema.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct SchemableIdentifierNode {
    /// The schema, when the name is qualified.
    pub schema: Option<IdentifierNode>,
    /// The name.
    pub identifier: IdentifierNode,
}
