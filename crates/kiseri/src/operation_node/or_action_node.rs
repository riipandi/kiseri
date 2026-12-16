//! Mirrors Kysely's `operation-node/or-action-node.ts`.

/// The conflict action of `insert or <action>`.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrActionNode {
    /// The action.
    pub action: OrAction,
}

/// What `insert or ...` does when a row conflicts.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrAction {
    /// `abort`.
    Abort,
    /// `fail`.
    Fail,
    /// `ignore`.
    Ignore,
    /// `replace`.
    Replace,
    /// `rollback`.
    Rollback,
}

impl OrAction {
    /// The keyword as SQL writes it.
    ///
    /// Since v0.1.0.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Abort => "abort",
            Self::Fail => "fail",
            Self::Ignore => "ignore",
            Self::Replace => "replace",
            Self::Rollback => "rollback",
        }
    }
}
