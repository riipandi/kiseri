//! Mirrors Kysely's `operation-node/selection-node.ts`.

use super::{AliasNode, ColumnNode, ReferenceNode, SelectAllNode};

/// One item of a `select` or `returning` list.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectionNode {
    /// The selected item.
    pub selection: SelectionNodeChild,
}

/// Anything a selection list may hold.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub enum SelectionNodeChild {
    /// A column reference.
    Reference(ReferenceNode),
    /// A bare column name.
    Column(ColumnNode),
    /// An aliased expression.
    Alias(AliasNode),
    /// The `*` selection.
    SelectAll(SelectAllNode),
}
