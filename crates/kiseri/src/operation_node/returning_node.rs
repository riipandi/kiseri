//! Mirrors Kysely's `operation-node/returning-node.ts`.

use super::SelectionNode;

/// A `returning` clause.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct ReturningNode {
    /// The returned columns.
    pub selections: Vec<SelectionNode>,
}
