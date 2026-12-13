//! Mirrors Kysely's `operation-node/create-table-node.ts`.

use super::{ColumnDefinitionNode, ConstraintNode, ExpressionNode, TableNode};

/// What a temporary table does at the end of a transaction.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnCommitAction {
    /// `preserve rows`.
    PreserveRows,
    /// `delete rows`.
    DeleteRows,
    /// `drop`.
    Drop,
}

impl OnCommitAction {
    /// The SQL spelling.
    ///
    /// Since v0.1.0.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PreserveRows => "preserve rows",
            Self::DeleteRows => "delete rows",
            Self::Drop => "drop",
        }
    }
}

/// A `create table` statement.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct CreateTableNode {
    /// The table.
    pub table: TableNode,
    /// The column definitions.
    pub columns: Vec<ColumnDefinitionNode>,
    /// The table constraints.
    pub constraints: Vec<ConstraintNode>,
    /// `temporary`.
    pub temporary: bool,
    /// `if not exists`.
    pub if_not_exists: bool,
    /// The `on commit` action.
    pub on_commit: Option<OnCommitAction>,
    /// SQL written after `create`.
    pub front_modifiers: Vec<ExpressionNode>,
    /// SQL written after the column list.
    pub end_modifiers: Vec<ExpressionNode>,
    /// The query of `create table ... as`; the column list is then left out.
    pub select_query: Option<ExpressionNode>,
}
