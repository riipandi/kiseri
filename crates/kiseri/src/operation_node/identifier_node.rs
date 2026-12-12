//! Mirrors Kysely's `operation-node/identifier-node.ts`.

/// A name the compiler always quotes.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct IdentifierNode {
    /// The unquoted name.
    pub name: String,
}
