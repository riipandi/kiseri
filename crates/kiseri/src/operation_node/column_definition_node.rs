//! Mirrors Kysely's `operation-node/column-definition-node.ts`.

use super::{CheckConstraintNode, ColumnNode, DefaultValueNode, ExpressionNode, GeneratedNode, ReferencesNode};

/// A column in `create table` or `add column`.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct ColumnDefinitionNode {
    /// The column name.
    pub column: ColumnNode,
    /// A `DataTypeNode` or an expression.
    pub data_type: ExpressionNode,
    /// The inline `references` clause.
    pub references: Option<ReferencesNode>,
    /// `primary key`.
    pub primary_key: bool,
    /// `autoincrement` on SQLite.
    pub auto_increment: bool,
    /// `unique`.
    pub unique: bool,
    /// `not null`.
    pub not_null: bool,
    /// The `default` clause.
    pub default_to: Option<DefaultValueNode>,
    /// The inline `check` clause.
    pub check: Option<CheckConstraintNode>,
    /// The generated-column clause.
    pub generated: Option<GeneratedNode>,
    /// SQL written after the data type.
    pub front_modifiers: Vec<ExpressionNode>,
    /// SQL written at the end of the definition.
    pub end_modifiers: Vec<ExpressionNode>,
    /// `nulls not distinct`.
    pub nulls_not_distinct: bool,
    /// `if not exists`, for `add column`.
    pub if_not_exists: bool,
    /// Whether the type is followed by `unsigned`.
    ///
    /// Since v0.3.0.
    pub unsigned: bool,
}
