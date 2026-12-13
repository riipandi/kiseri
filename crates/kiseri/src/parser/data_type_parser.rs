//! Mirrors Kysely's `parser/data-type-parser.ts`.

use crate::operation_node::{DataTypeNode, ExpressionNode};
use crate::{Expression, Result};

/// What a column's data type may be: one of the listed types as text, or an
/// [`Expression`] for any other (`sql::raw("int4range")`).
///
/// Text outside the list is an [`Error::InvalidDataType`](crate::Error::InvalidDataType) that
/// `compile()` returns, because a data type is written into the SQL as it is.
///
/// Since v0.1.0.
pub trait IntoDataType {
    /// Parses the data type into a node, or returns the error it carries.
    fn into_data_type(self) -> Result<ExpressionNode>;
}

impl IntoDataType for &str {
    fn into_data_type(self) -> Result<ExpressionNode> {
        DataTypeNode::new(self).map(ExpressionNode::DataType)
    }
}

impl IntoDataType for String {
    fn into_data_type(self) -> Result<ExpressionNode> {
        self.as_str().into_data_type()
    }
}

impl IntoDataType for Expression {
    fn into_data_type(self) -> Result<ExpressionNode> {
        self.into_node()
    }
}
