//! Mirrors Kysely's `operation-node/json-operator-chain-node.ts`.

use super::{OperatorNode, ValueNode};

/// A traversal written with one operator per step: every step but the last is `->`, and the last
/// is the operator, as in `->'auth'->>'roles'`.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct JsonOperatorChainNode {
    /// The operator of the last step.
    pub operator: OperatorNode,
    /// The member names and positions, written into the SQL.
    pub values: Vec<ValueNode>,
}
