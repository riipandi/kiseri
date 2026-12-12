//! Mirrors Kysely's `operation-node/operator-node.ts`.

/// An operator.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct OperatorNode {
    /// The operator text, emitted as written; builders store only text that matched the known operator list.
    pub operator: String,
}
