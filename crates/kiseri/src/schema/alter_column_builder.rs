//! Mirrors Kysely's `schema/alter-column-builder.ts`.

use crate::operation_node::AlterColumnNode;
use crate::parser::data_type_parser::IntoDataType;
use crate::parser::default_value_parser::parse_default_value;
use crate::parser::reference_parser::parse_column_name;
use crate::parser::value_parser::IntoOperand;
use crate::query_builder::keep;
use crate::{Error, Result};

/// Picks the one change an `alter column` makes. The closure of
/// [`AlterTableBuilder::alter_column`](super::AlterTableBuilder::alter_column) takes it and
/// returns an [`AlteredColumnBuilder`].
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct AlterColumnBuilder {
    column: String,
}

impl AlterColumnBuilder {
    pub(crate) fn new(column: &str) -> Self {
        Self {
            column: column.to_owned(),
        }
    }

    fn alter(&self, change: impl FnOnce(&mut AlterColumnNode) -> Result<()>) -> AlteredColumnBuilder {
        let mut node = AlterColumnNode {
            column: parse_column_name(&self.column),
            data_type: None,
            set_default: None,
            drop_default: false,
            set_not_null: false,
            drop_not_null: false,
        };
        let mut error = None;
        keep(&mut error, change(&mut node));
        AlteredColumnBuilder { node, error }
    }

    /// Writes `alter column ... type <data type>`.
    ///
    /// Since v0.1.0.
    pub fn set_data_type(self, data_type: impl IntoDataType) -> AlteredColumnBuilder {
        self.alter(|node| {
            node.data_type = Some(data_type.into_data_type()?);
            Ok(())
        })
    }

    /// Writes `alter column ... set default <value>`; the value is written into the SQL as
    /// [`ColumnDefinitionBuilder::default_to`](super::ColumnDefinitionBuilder::default_to) does.
    ///
    /// Since v0.1.0.
    pub fn set_default(self, value: impl IntoOperand) -> AlteredColumnBuilder {
        self.alter(|node| {
            node.set_default = Some(parse_default_value(value)?);
            Ok(())
        })
    }

    /// Writes `alter column ... drop default`.
    ///
    /// Since v0.1.0.
    pub fn drop_default(self) -> AlteredColumnBuilder {
        self.alter(|node| {
            node.drop_default = true;
            Ok(())
        })
    }

    /// Writes `alter column ... set not null`.
    ///
    /// Since v0.1.0.
    pub fn set_not_null(self) -> AlteredColumnBuilder {
        self.alter(|node| {
            node.set_not_null = true;
            Ok(())
        })
    }

    /// Writes `alter column ... drop not null`.
    ///
    /// Since v0.1.0.
    pub fn drop_not_null(self) -> AlteredColumnBuilder {
        self.alter(|node| {
            node.drop_not_null = true;
            Ok(())
        })
    }
}

/// The change an [`AlterColumnBuilder`] picked.
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct AlteredColumnBuilder {
    node: AlterColumnNode,
    error: Option<Error>,
}

impl AlteredColumnBuilder {
    pub(crate) fn into_node(self) -> Result<AlterColumnNode> {
        match self.error {
            Some(error) => Err(error),
            None => Ok(self.node),
        }
    }
}
