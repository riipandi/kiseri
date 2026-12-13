//! Mirrors Kysely's `operation-node/raw-node.ts`.

use super::ExpressionNode;
use crate::sql::IntoRawSql;

/// SQL text interleaved with parameters.
///
/// The fragments are emitted verbatim, so the fields are private and the only public constructor,
/// [`RawNode::new`], takes text through [`IntoRawSql`]: a string literal or an `AssertSqlSafe`
/// text, never a bare `String`. Between fragment `i` and fragment `i + 1` sits `parameters[i]`.
///
/// ```compile_fail
/// use kiseri::operation_node::{Op, RawNode};
///
/// let user_input = String::from("1; drop table wizard; --");
/// let _ = Op::Custom(RawNode::new(user_input, vec![]));
/// ```
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct RawNode {
    sql_fragments: Vec<String>,
    parameters: Vec<ExpressionNode>,
}

impl RawNode {
    /// A node holding `sql` as one fragment, followed by `parameters` in order with no text
    /// between them.
    ///
    /// Since v0.1.0.
    pub fn new(sql: impl IntoRawSql, parameters: Vec<ExpressionNode>) -> Self {
        let mut sql_fragments = vec![String::new(); parameters.len() + 1];
        sql_fragments[0] = sql.into_raw_sql();
        Self {
            sql_fragments,
            parameters,
        }
    }

    /// Builds a node from fragments the crate wrote itself, with text between the parameters.
    pub(crate) fn from_fragments(sql_fragments: Vec<String>, parameters: Vec<ExpressionNode>) -> Self {
        Self {
            sql_fragments,
            parameters,
        }
    }

    /// The literal SQL text pieces.
    ///
    /// Since v0.1.0.
    pub fn sql_fragments(&self) -> &[String] {
        &self.sql_fragments
    }

    /// The nodes placed between the fragments.
    ///
    /// Since v0.1.0.
    pub fn parameters(&self) -> &[ExpressionNode] {
        &self.parameters
    }

    /// The same text with every parameter replaced by `parameters`; the fragments are kept, so a
    /// transformer can rewrite the children without touching the SQL text.
    pub(crate) fn with_parameters(self, parameters: Vec<ExpressionNode>) -> Self {
        Self { parameters, ..self }
    }
}
