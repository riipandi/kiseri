//! Mirrors Kysely's `schema/column-definition-builder.ts`, for the options SQLite and Postgres
//! have (`unsigned` and `identity` are MySQL and MSSQL only).

use crate::operation_node::{
    CheckConstraintNode, ColumnDefinitionNode, DefaultValueNode, ExpressionNode, GeneratedNode, OnModifyForeignAction,
    ReferenceColumn, ReferencesNode,
};
use crate::parser::data_type_parser::IntoDataType;
use crate::parser::default_value_parser::parse_default_value;
use crate::parser::reference_parser::{parse_column_name, parse_string_reference};
use crate::parser::value_parser::IntoOperand;
use crate::query_builder::keep;
use crate::{Error, Expression, Result};

/// Builds the options of one column: its constraints, default, and generated value. The
/// `add_column_with` methods of the table builders hand it to a closure.
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri_sqlite::SqliteDialect;
///
/// let db = Kiseri::new(SqliteDialect::compile_only());
/// let query = db
///     .schema()
///     .create_table("house")
///     .add_column_with("id", "integer", |col| col.primary_key().auto_increment().not_null())
///     .add_column_with("name", "text", |col| col.unique().default_to("Gryffindor"))
///     .compile()?;
/// assert_eq!(
///     query.sql,
///     r#"create table "house" ("id" integer not null primary key autoincrement, "name" text default 'Gryffindor' unique)"#
/// );
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct ColumnDefinitionBuilder {
    node: ColumnDefinitionNode,
    error: Option<Error>,
}

/// Parses the arguments of `add_column` and runs the callback; returns the column or the first
/// error.
pub(crate) fn define_column(
    name: &str,
    data_type: impl IntoDataType,
    build: impl FnOnce(ColumnDefinitionBuilder) -> ColumnDefinitionBuilder,
) -> Result<ColumnDefinitionNode> {
    let data_type = data_type.into_data_type()?;
    let builder = build(ColumnDefinitionBuilder::new(name, data_type));
    match builder.error {
        Some(error) => Err(error),
        None => Ok(builder.node),
    }
}

impl ColumnDefinitionBuilder {
    fn new(name: &str, data_type: ExpressionNode) -> Self {
        Self {
            node: ColumnDefinitionNode {
                column: parse_column_name(name),
                data_type,
                references: None,
                primary_key: false,
                auto_increment: false,
                unique: false,
                not_null: false,
                default_to: None,
                check: None,
                generated: None,
                front_modifiers: Vec::new(),
                end_modifiers: Vec::new(),
                nulls_not_distinct: false,
                if_not_exists: false,
                unsigned: false,
            },
            error: None,
        }
    }

    /// Adds `autoincrement` on SQLite. Postgres has no such keyword: use a `serial` type or
    /// `generated_always_as_identity`.
    ///
    /// Since v0.1.0.
    pub fn auto_increment(mut self) -> Self {
        self.node.auto_increment = true;
        self
    }

    /// Adds `primary key`.
    ///
    /// Since v0.1.0.
    pub fn primary_key(mut self) -> Self {
        self.node.primary_key = true;
        self
    }

    /// Adds `references table (column)`; `reference` is `table.column` or `schema.table.column`.
    /// Any other shape is an [`Error::InvalidReference`] that `compile()` returns.
    ///
    /// Since v0.1.0.
    pub fn references(mut self, reference: &str) -> Self {
        let parsed = parse_string_reference(reference).and_then(|parsed| match (parsed.table, parsed.column) {
            (Some(table), ReferenceColumn::Column(column)) => Ok(ReferencesNode {
                table,
                columns: vec![column],
                on_delete: None,
                on_update: None,
            }),
            _ => Err(Error::InvalidReference {
                reference: reference.to_owned(),
            }),
        });
        if let Some(references) = keep(&mut self.error, parsed) {
            self.node.references = Some(references);
        }
        self
    }

    /// Adds `on delete <action>` to the `references` clause; without one it is an
    /// [`Error::InvalidColumnDefinition`] that `compile()` returns.
    ///
    /// Since v0.1.0.
    pub fn on_delete(mut self, action: OnModifyForeignAction) -> Self {
        match &mut self.node.references {
            Some(references) => references.on_delete = Some(action),
            None => self.reject("`on delete` needs `references` first"),
        }
        self
    }

    /// Adds `on update <action>` to the `references` clause; without one it is an
    /// [`Error::InvalidColumnDefinition`] that `compile()` returns.
    ///
    /// Since v0.1.0.
    pub fn on_update(mut self, action: OnModifyForeignAction) -> Self {
        match &mut self.node.references {
            Some(references) => references.on_update = Some(action),
            None => self.reject("`on update` needs `references` first"),
        }
        self
    }

    /// Adds `unique`.
    ///
    /// Since v0.1.0.
    pub fn unique(mut self) -> Self {
        self.node.unique = true;
        self
    }

    /// Adds `not null`.
    ///
    /// Since v0.1.0.
    pub fn not_null(mut self) -> Self {
        self.node.not_null = true;
        self
    }

    /// Adds `default <value>`. A value is written into the SQL, since DDL takes no parameters: text
    /// is quoted and escaped for the dialect, and bytes or a float that is not finite are an
    /// [`Error::InvalidImmediateValue`]. An [`Expression`] such as `sql::raw("now()")` is written
    /// as it is.
    ///
    /// Since v0.1.0.
    pub fn default_to(mut self, value: impl IntoOperand) -> Self {
        if let Some(default_value) = keep(&mut self.error, parse_default_value(value)) {
            self.node.default_to = Some(DefaultValueNode { default_value });
        }
        self
    }

    /// Adds `check (<expression>)`. A value is written into the SQL, since DDL takes no
    /// parameters; a list of values is an [`Error::InvalidImmediateValue`].
    ///
    /// Since v0.1.0.
    pub fn check(mut self, expression: Expression) -> Self {
        if let Some(expression) = keep(&mut self.error, expression.into_node().and_then(super::immediate)) {
            self.node.check = Some(CheckConstraintNode { expression, name: None });
        }
        self
    }

    /// Adds `generated always as (<expression>)`; follow it with `stored` where the database
    /// needs it. A value is written into the SQL, since DDL takes no parameters; a list of
    /// values is an [`Error::InvalidImmediateValue`].
    ///
    /// Since v0.1.0.
    pub fn generated_always_as(mut self, expression: Expression) -> Self {
        if let Some(expression) = keep(&mut self.error, expression.into_node().and_then(super::immediate)) {
            self.node.generated = Some(GeneratedNode {
                by_default: false,
                always: true,
                identity: false,
                stored: false,
                expression: Some(expression),
            });
        }
        self
    }

    /// Adds `generated always as identity`.
    ///
    /// Since v0.1.0.
    pub fn generated_always_as_identity(mut self) -> Self {
        self.node.generated = Some(GeneratedNode {
            by_default: false,
            always: true,
            identity: true,
            stored: false,
            expression: None,
        });
        self
    }

    /// Adds `generated by default as identity`.
    ///
    /// Since v0.1.0.
    pub fn generated_by_default_as_identity(mut self) -> Self {
        self.node.generated = Some(GeneratedNode {
            by_default: true,
            always: false,
            identity: true,
            stored: false,
            expression: None,
        });
        self
    }

    /// Adds `stored` to a generated column; without `generated_always_as` first it is an
    /// [`Error::InvalidColumnDefinition`] that `compile()` returns.
    ///
    /// Since v0.1.0.
    pub fn stored(mut self) -> Self {
        match &mut self.node.generated {
            Some(generated) => generated.stored = true,
            None => self.reject("`stored` needs `generated_always_as` first"),
        }
        self
    }

    /// Adds `nulls not distinct` (Postgres 15 and later).
    ///
    /// Since v0.1.0.
    pub fn nulls_not_distinct(mut self) -> Self {
        self.node.nulls_not_distinct = true;
        self
    }

    /// Adds `if not exists` before the column name, for `add column` on Postgres.
    ///
    /// Since v0.1.0.
    pub fn if_not_exists(mut self) -> Self {
        self.node.if_not_exists = true;
        self
    }

    /// Adds `unsigned` after the data type (MySQL and MariaDB). Postgres and SQLite have no such
    /// modifier, so `compile()` fails there with [`Error::UnsupportedClause`].
    ///
    /// Since v0.3.0.
    pub fn unsigned(mut self) -> Self {
        self.node.unsigned = true;
        self
    }

    /// Adds SQL after the data type. A value is written into the SQL, since DDL takes no
    /// parameters; a list of values is an [`Error::InvalidImmediateValue`].
    ///
    /// Since v0.1.0.
    pub fn modify_front(mut self, modifier: Expression) -> Self {
        if let Some(modifier) = keep(&mut self.error, modifier.into_node().and_then(super::immediate)) {
            self.node.front_modifiers.push(modifier);
        }
        self
    }

    /// Adds SQL at the end of the column definition. A value is written into the SQL, since DDL
    /// takes no parameters; a list of values is an [`Error::InvalidImmediateValue`].
    ///
    /// Since v0.1.0.
    pub fn modify_end(mut self, modifier: Expression) -> Self {
        if let Some(modifier) = keep(&mut self.error, modifier.into_node().and_then(super::immediate)) {
            self.node.end_modifiers.push(modifier);
        }
        self
    }

    fn reject(&mut self, message: &str) {
        self.error.get_or_insert(Error::InvalidColumnDefinition {
            message: message.to_owned(),
        });
    }
}
