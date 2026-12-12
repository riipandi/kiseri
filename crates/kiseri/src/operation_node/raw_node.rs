//! Mirrors Kysely's `operation-node/raw-node.ts`.

use super::ExpressionNode;

/// SQL text interleaved with parameters.
///
/// The fragments are emitted verbatim; only trusted text belongs in them. Between fragment `i`
/// and fragment `i + 1` sits `parameters[i]`.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct RawNode {
    /// The literal SQL text pieces.
    pub sql_fragments: Vec<String>,
    /// The nodes placed between the fragments.
    pub parameters: Vec<ExpressionNode>,
}
