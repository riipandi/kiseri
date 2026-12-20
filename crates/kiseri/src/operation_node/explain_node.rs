//! Mirrors Kysely's `operation-node/explain-node.ts`.

use super::ExpressionNode;

/// The `explain` that precedes a query, with the format and the options it names.
///
/// Since v0.5.0.
#[derive(Clone, Debug, PartialEq)]
pub struct ExplainNode {
    /// The `format` of the plan.
    pub format: Option<ExplainFormat>,
    /// The options between `explain` and the query, such as Postgres's `analyze` or MySQL's
    /// `analyze`; written as the expression is.
    pub options: Option<ExpressionNode>,
}

/// The `format` of an [`ExplainNode`]. Each database reads a few of them: Postgres `text`, `xml`,
/// `json`, and `yaml`; MySQL `traditional`, `json`, and `tree`; MariaDB `traditional` and `json`.
/// The database rejects the others when the statement runs.
///
/// Since v0.5.0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ExplainFormat {
    /// `text`.
    Text,
    /// `xml`.
    Xml,
    /// `json`.
    Json,
    /// `yaml`.
    Yaml,
    /// `traditional`.
    Traditional,
    /// `tree`.
    Tree,
}

impl ExplainFormat {
    /// The keyword the SQL writes after `format`.
    ///
    /// Since v0.5.0.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Xml => "xml",
            Self::Json => "json",
            Self::Yaml => "yaml",
            Self::Traditional => "traditional",
            Self::Tree => "tree",
        }
    }
}
