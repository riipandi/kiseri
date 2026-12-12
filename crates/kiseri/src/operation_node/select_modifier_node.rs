//! Mirrors Kysely's `operation-node/select-modifier-node.ts`.

/// A keyword placed right after `select`, such as `distinct`.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectModifierNode {
    /// The keyword.
    pub modifier: SelectModifier,
}

/// The keyword of a [`SelectModifierNode`].
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SelectModifier {
    /// `distinct`.
    Distinct,
}
