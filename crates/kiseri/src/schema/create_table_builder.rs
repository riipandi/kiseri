//! Mirrors Kysely's `schema/create-table-builder.ts`, for the options SQLite and Postgres have
//! (inline `index` clauses are MySQL only).

use super::column_definition_builder::{ColumnDefinitionBuilder, define_column};
use super::constraint_builders::{
    ForeignKeyConstraintBuilder, PrimaryKeyConstraintBuilder, UniqueConstraintBuilder, check_constraint,
    foreign_key_builder, foreign_key_constraint, into_foreign_key_node, primary_key_constraint, unique_constraint,
};
use super::{compile_methods, immediate, placeholder_table};
use crate::operation_node::{ConstraintNode, CreateTableNode, OnCommitAction, RootNode};
use crate::parser::data_type_parser::IntoDataType;
use crate::parser::reference_parser::IntoNames;
use crate::parser::table_parser::parse_table;
use crate::query_builder::{QueryContext, SelectQueryBuilder, keep};
use crate::query_id::QueryId;
use crate::{Error, Expression};

/// Builds a `create table` statement.
///
/// A column is `add_column(name, data_type)`, or `add_column_with` and a closure for its options.
/// The data type is one of the listed types as text (`"integer"`, `"varchar(255)"`,
/// `"numeric(10, 2)"`, `"timestamptz"`, `"jsonb"`, ...); any other text is an
/// [`Error::InvalidDataType`] that `compile()` returns, and a type outside the list is an
/// [`Expression`] such as `sql::raw("int4range")`.
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri_postgres::PostgresDialect;
/// use kiseri::operation_node::OnModifyForeignAction;
///
/// let db = Kiseri::new(PostgresDialect::compile_only());
/// let query = db
///     .schema()
///     .create_table("spell")
///     .if_not_exists()
///     .add_column_with("id", "bigserial", |col| col.primary_key())
///     .add_column_with("wizard_id", "integer", |col| {
///         col.references("wizard.id").on_delete(OnModifyForeignAction::Cascade)
///     })
///     .add_column_with("name", "text", |col| col.not_null().default_to("Lumos"))
///     .add_unique_constraint("spell_name_unique", ["name"])
///     .compile()?;
/// assert_eq!(
///     query.sql,
///     concat!(
///         r#"create table if not exists "spell" ("id" bigserial primary key, "#,
///         r#""wizard_id" integer references "wizard" ("id") on delete cascade, "#,
///         r#""name" text default E'Lumos' not null, "#,
///         r#"constraint "spell_name_unique" unique ("name"))"#,
///     )
/// );
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct CreateTableBuilder {
    context: QueryContext,
    node: CreateTableNode,
    error: Option<Error>,
    query_id: QueryId,
}

impl CreateTableBuilder {
    pub(crate) fn new(context: QueryContext, table: &str) -> Self {
        let mut error = None;
        let table = keep(&mut error, parse_table(table)).unwrap_or_else(placeholder_table);
        Self {
            context,
            node: CreateTableNode {
                table,
                columns: Vec::new(),
                constraints: Vec::new(),
                temporary: false,
                if_not_exists: false,
                on_commit: None,
                front_modifiers: Vec::new(),
                end_modifiers: Vec::new(),
                select_query: None,
            },
            error,
            query_id: QueryId::new(),
        }
    }

    /// Adds `temporary`.
    ///
    /// Since v0.1.0.
    pub fn temporary(mut self) -> Self {
        self.node.temporary = true;
        self
    }

    /// Adds `on commit <action>`, for a temporary table.
    ///
    /// Since v0.1.0.
    pub fn on_commit(mut self, action: OnCommitAction) -> Self {
        self.node.on_commit = Some(action);
        self
    }

    /// Adds `if not exists`.
    ///
    /// Since v0.1.0.
    pub fn if_not_exists(mut self) -> Self {
        self.node.if_not_exists = true;
        self
    }

    /// Adds a column with no options.
    ///
    /// Since v0.1.0.
    pub fn add_column(self, name: &str, data_type: impl IntoDataType) -> Self {
        self.add_column_with(name, data_type, |col| col)
    }

    /// Adds a column and sets its options in the closure.
    ///
    /// Since v0.1.0.
    pub fn add_column_with(
        mut self,
        name: &str,
        data_type: impl IntoDataType,
        build: impl FnOnce(ColumnDefinitionBuilder) -> ColumnDefinitionBuilder,
    ) -> Self {
        if let Some(column) = keep(&mut self.error, define_column(name, data_type, build)) {
            self.node.columns.push(column);
        }
        self
    }

    /// Adds a `primary key` constraint over `columns`.
    ///
    /// Since v0.1.0.
    pub fn add_primary_key_constraint(self, constraint_name: &str, columns: impl IntoNames) -> Self {
        self.add_primary_key_constraint_with(constraint_name, columns, |constraint| constraint)
    }

    /// Adds a `primary key` constraint and sets its options in the closure.
    ///
    /// Since v0.1.0.
    pub fn add_primary_key_constraint_with(
        mut self,
        constraint_name: &str,
        columns: impl IntoNames,
        build: impl FnOnce(PrimaryKeyConstraintBuilder) -> PrimaryKeyConstraintBuilder,
    ) -> Self {
        self.node
            .constraints
            .push(primary_key_constraint(constraint_name, columns, build));
        self
    }

    /// Adds a `unique` constraint over `columns`.
    ///
    /// Since v0.1.0.
    pub fn add_unique_constraint(self, constraint_name: &str, columns: impl IntoNames) -> Self {
        self.add_unique_constraint_with(constraint_name, columns, |constraint| constraint)
    }

    /// Adds a `unique` constraint and sets its options in the closure.
    ///
    /// Since v0.1.0.
    pub fn add_unique_constraint_with(
        mut self,
        constraint_name: &str,
        columns: impl IntoNames,
        build: impl FnOnce(UniqueConstraintBuilder) -> UniqueConstraintBuilder,
    ) -> Self {
        self.node
            .constraints
            .push(unique_constraint(constraint_name, columns, build));
        self
    }

    /// Adds a `check` constraint. A value is written into the SQL, since DDL takes no parameters;
    /// a list of values is an [`Error::InvalidImmediateValue`].
    ///
    /// Since v0.1.0.
    pub fn add_check_constraint(mut self, constraint_name: &str, check: Expression) -> Self {
        if let Some(constraint) = keep(&mut self.error, check_constraint(constraint_name, check)) {
            self.node.constraints.push(constraint);
        }
        self
    }

    /// Adds a `foreign key` constraint from `columns` to `target_columns` of `target_table`
    /// (`table` or `schema.table`).
    ///
    /// Since v0.1.0.
    pub fn add_foreign_key_constraint(
        self,
        constraint_name: &str,
        columns: impl IntoNames,
        target_table: &str,
        target_columns: impl IntoNames,
    ) -> Self {
        self.add_foreign_key_constraint_with(constraint_name, columns, target_table, target_columns, |constraint| {
            constraint
        })
    }

    /// Adds a `foreign key` constraint and sets its options in the closure.
    ///
    /// Since v0.1.0.
    pub fn add_foreign_key_constraint_with(
        mut self,
        constraint_name: &str,
        columns: impl IntoNames,
        target_table: &str,
        target_columns: impl IntoNames,
        build: impl FnOnce(ForeignKeyConstraintBuilder) -> ForeignKeyConstraintBuilder,
    ) -> Self {
        let node = foreign_key_constraint(constraint_name, columns, target_table, target_columns);
        if let Some(node) = keep(&mut self.error, node) {
            let node = into_foreign_key_node(build(foreign_key_builder(node)));
            self.node.constraints.push(ConstraintNode::ForeignKey(node));
        }
        self
    }

    /// Adds SQL after `create`, before `table`. A value is written into the SQL, since DDL takes
    /// no parameters; a list of values is an [`Error::InvalidImmediateValue`].
    ///
    /// Since v0.1.0.
    pub fn modify_front(mut self, modifier: Expression) -> Self {
        if let Some(modifier) = keep(&mut self.error, modifier.into_node().and_then(immediate)) {
            self.node.front_modifiers.push(modifier);
        }
        self
    }

    /// Adds SQL after the column list, such as SQLite's `strict`. A value is written into the
    /// SQL, since DDL takes no parameters; a list of values is an [`Error::InvalidImmediateValue`].
    ///
    /// Since v0.1.0.
    pub fn modify_end(mut self, modifier: Expression) -> Self {
        if let Some(modifier) = keep(&mut self.error, modifier.into_node().and_then(immediate)) {
            self.node.end_modifiers.push(modifier);
        }
        self
    }

    /// Makes the statement `create table ... as <query>`; the column list is left out.
    ///
    /// Since v0.1.0.
    pub fn as_(mut self, query: SelectQueryBuilder) -> Self {
        if let Some(query) = keep(&mut self.error, query.into_node()) {
            self.node.select_query = Some(query);
        }
        self
    }

    /// Makes the statement `create table ... as <expression>`, for a query written as raw SQL.
    ///
    /// Since v0.1.0.
    pub fn as_expr(mut self, query: Expression) -> Self {
        if let Some(query) = keep(&mut self.error, query.into_node()) {
            self.node.select_query = Some(query);
        }
        self
    }

    fn root(&self) -> RootNode {
        RootNode::CreateTable(Box::new(self.node.clone()))
    }
}

compile_methods!(CreateTableBuilder);
