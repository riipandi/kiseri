//! Mirrors Kysely's `schema/alter-table-builder.ts` and the builders it returns, for the
//! alterations SQLite and Postgres have, and MySQL's `modify column` and `add index`.
//!
//! As in Kysely the type says what may follow: after `rename_to` or a constraint only `compile`
//! and `execute`, after a column alteration more column alterations.

use super::column_definition_builder::{ColumnDefinitionBuilder, define_column};
use super::constraint_builders::{
    PrimaryKeyConstraintBuilder, UniqueConstraintBuilder, check_constraint, deferrable_methods,
    foreign_key_action_methods, foreign_key_constraint, primary_key_constraint, unique_constraint,
};
use super::{AlterColumnBuilder, AlteredColumnBuilder, compile_methods, placeholder_table};
use crate::operation_node::{
    AddColumnNode, AddConstraintNode, AddIndexNode, AlterTableColumnAlterationNode, AlterTableNode, ConstraintNode,
    DropColumnNode, DropConstraintModifier, DropConstraintNode, ForeignKeyConstraintNode, ModifyColumnNode,
    OnModifyForeignAction, RawNode, RenameColumnNode, RenameConstraintNode, RootNode,
};
use crate::parser::data_type_parser::IntoDataType;
use crate::parser::identifier;
use crate::parser::reference_parser::{IntoNames, parse_column_name, parse_ordered_column_name};
use crate::parser::table_parser::parse_table;
use crate::query_builder::{QueryContext, keep};
use crate::query_id::QueryId;
use crate::sql::IntoRawSql;
use crate::{Error, Expression};

type Parts = (QueryContext, AlterTableNode, Option<Error>, QueryId);

/// Defines a builder over an `alter table` node with its conversions and `compile` and `execute`.
macro_rules! alter_table_builder {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone)]
        pub struct $name {
            context: QueryContext,
            node: AlterTableNode,
            error: Option<Error>,
            query_id: QueryId,
        }

        // The builders convert into each other; each uses a subset of these.
        #[allow(dead_code)]
        impl $name {
            fn from_parts((context, node, error, query_id): Parts) -> Self {
                Self { context, node, error, query_id }
            }

            fn into_parts(self) -> Parts {
                (self.context, self.node, self.error, self.query_id)
            }

            fn root(&self) -> RootNode {
                RootNode::AlterTable(Box::new(self.node.clone()))
            }
        }

        compile_methods!($name);
    };
}

alter_table_builder!(
    /// Starts an `alter table` statement: renames the table, moves it to a schema, adds or drops a
    /// constraint, or begins a list of column alterations.
    ///
    /// ```
    /// use kiseri::Kiseri;
    /// use kiseri_postgres::PostgresDialect;
    ///
    /// let db = Kiseri::new(PostgresDialect::compile_only());
    /// let query = db
    ///     .schema()
    ///     .alter_table("wizard")
    ///     .add_column("patronus", "text")
    ///     .rename_column("first_name", "given_name")
    ///     .compile()?;
    /// assert_eq!(
    ///     query.sql,
    ///     r#"alter table "wizard" add column "patronus" text, rename column "first_name" to "given_name""#
    /// );
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    AlterTableBuilder
);

alter_table_builder!(
    /// An `alter table` statement with column alterations; more can follow.
    ///
    /// Since v0.1.0.
    AlterTableColumnAlteringBuilder
);

alter_table_builder!(
    /// An `alter table ... add index` statement (MySQL and MariaDB): the columns, the type, and
    /// `unique` follow; then `compile` and `execute`.
    ///
    /// Since v0.3.0.
    AlterTableAddIndexBuilder
);

alter_table_builder!(
    /// An `alter table` statement that is complete: only `compile` and `execute` follow.
    ///
    /// Since v0.1.0.
    AlterTableExecutor
);

alter_table_builder!(
    /// An `alter table ... drop constraint` statement.
    ///
    /// Since v0.1.0.
    AlterTableDropConstraintBuilder
);

/// An `alter table ... add constraint ... foreign key` statement.
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct AlterTableAddForeignKeyConstraintBuilder {
    context: QueryContext,
    node: AlterTableNode,
    constraint: ForeignKeyConstraintNode,
    error: Option<Error>,
    query_id: QueryId,
}

impl AlterTableAddForeignKeyConstraintBuilder {
    fn constraint(&mut self) -> &mut ForeignKeyConstraintNode {
        &mut self.constraint
    }

    fn root(&self) -> RootNode {
        let mut node = self.node.clone();
        node.add_constraint = Some(AddConstraintNode {
            constraint: ConstraintNode::ForeignKey(self.constraint.clone()),
        });
        RootNode::AlterTable(Box::new(node))
    }
}

deferrable_methods!(AlterTableAddForeignKeyConstraintBuilder);
foreign_key_action_methods!(AlterTableAddForeignKeyConstraintBuilder);
compile_methods!(AlterTableAddForeignKeyConstraintBuilder);

/// Builds the options of a `drop column`.
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct DropColumnBuilder {
    node: DropColumnNode,
}

impl DropColumnBuilder {
    /// Adds `if exists`.
    ///
    /// Since v0.1.0.
    pub fn if_exists(mut self) -> Self {
        self.node.if_exists = true;
        self
    }
}

impl AlterTableBuilder {
    pub(crate) fn new(context: QueryContext, table: &str) -> Self {
        let mut error = None;
        let table = keep(&mut error, parse_table(table)).unwrap_or_else(placeholder_table);
        Self {
            context,
            node: AlterTableNode {
                table,
                rename_to: None,
                set_schema: None,
                column_alterations: Vec::new(),
                add_constraint: None,
                drop_constraint: None,
                rename_constraint: None,
                add_index: None,
            },
            error,
            query_id: QueryId::new(),
        }
    }

    /// Writes `rename to <new_table_name>`; the name is `table` or `schema.table`.
    ///
    /// Since v0.1.0.
    pub fn rename_to(mut self, new_table_name: &str) -> AlterTableExecutor {
        if let Some(table) = keep(&mut self.error, parse_table(new_table_name)) {
            self.node.rename_to = Some(table);
        }
        AlterTableExecutor::from_parts(self.into_parts())
    }

    /// Writes `set schema <new_schema>` (Postgres).
    ///
    /// Since v0.1.0.
    pub fn set_schema(mut self, new_schema: &str) -> AlterTableExecutor {
        self.node.set_schema = Some(identifier(new_schema));
        AlterTableExecutor::from_parts(self.into_parts())
    }

    /// Adds an `alter column`; the closure picks the change.
    ///
    /// Since v0.1.0.
    pub fn alter_column(
        self,
        column: &str,
        alteration: impl FnOnce(AlterColumnBuilder) -> AlteredColumnBuilder,
    ) -> AlterTableColumnAlteringBuilder {
        AlterTableColumnAlteringBuilder::from_parts(self.into_parts()).alter_column(column, alteration)
    }

    /// Adds a `drop column`.
    ///
    /// Since v0.1.0.
    pub fn drop_column(self, column: &str) -> AlterTableColumnAlteringBuilder {
        AlterTableColumnAlteringBuilder::from_parts(self.into_parts()).drop_column(column)
    }

    /// Adds a `drop column` and sets its options in the closure.
    ///
    /// Since v0.1.0.
    pub fn drop_column_with(
        self,
        column: &str,
        build: impl FnOnce(DropColumnBuilder) -> DropColumnBuilder,
    ) -> AlterTableColumnAlteringBuilder {
        AlterTableColumnAlteringBuilder::from_parts(self.into_parts()).drop_column_with(column, build)
    }

    /// Adds a `rename column ... to ...`.
    ///
    /// Since v0.1.0.
    pub fn rename_column(self, column: &str, new_column: &str) -> AlterTableColumnAlteringBuilder {
        AlterTableColumnAlteringBuilder::from_parts(self.into_parts()).rename_column(column, new_column)
    }

    /// Adds an `add column` with no options.
    ///
    /// Since v0.1.0.
    pub fn add_column(self, column_name: &str, data_type: impl IntoDataType) -> AlterTableColumnAlteringBuilder {
        AlterTableColumnAlteringBuilder::from_parts(self.into_parts()).add_column(column_name, data_type)
    }

    /// Adds an `add column` and sets its options in the closure.
    ///
    /// Since v0.1.0.
    pub fn add_column_with(
        self,
        column_name: &str,
        data_type: impl IntoDataType,
        build: impl FnOnce(ColumnDefinitionBuilder) -> ColumnDefinitionBuilder,
    ) -> AlterTableColumnAlteringBuilder {
        AlterTableColumnAlteringBuilder::from_parts(self.into_parts()).add_column_with(column_name, data_type, build)
    }

    /// Adds a `modify column` with no options (MySQL and MariaDB): the column takes the new type.
    ///
    /// Since v0.3.0.
    pub fn modify_column(self, column_name: &str, data_type: impl IntoDataType) -> AlterTableColumnAlteringBuilder {
        AlterTableColumnAlteringBuilder::from_parts(self.into_parts()).modify_column(column_name, data_type)
    }

    /// Adds a `modify column` and sets its options in the closure. The column is redefined, so an
    /// option the closure leaves out is gone from the column. Postgres and SQLite have no
    /// `modify column`, so `compile()` fails there with [`Error::UnsupportedClause`].
    ///
    /// ```
    /// use kiseri::{Clause, Error, Kiseri};
    /// use kiseri_postgres::PostgresDialect;
    ///
    /// let db = Kiseri::new(PostgresDialect::compile_only());
    /// let error = db
    ///     .schema()
    ///     .alter_table("wizard")
    ///     .modify_column_with("last_name", "varchar(255)", |col| col.not_null())
    ///     .compile()
    ///     .unwrap_err();
    /// assert!(matches!(error, Error::UnsupportedClause { clause, .. } if clause == Clause::ModifyColumn.name()));
    /// ```
    ///
    /// Since v0.3.0.
    pub fn modify_column_with(
        self,
        column_name: &str,
        data_type: impl IntoDataType,
        build: impl FnOnce(ColumnDefinitionBuilder) -> ColumnDefinitionBuilder,
    ) -> AlterTableColumnAlteringBuilder {
        AlterTableColumnAlteringBuilder::from_parts(self.into_parts()).modify_column_with(column_name, data_type, build)
    }

    /// Starts `add index <index_name>` (MySQL and MariaDB); the returned builder takes its
    /// columns. Postgres and SQLite create an index with
    /// [`create_index`](crate::schema::SchemaModule::create_index), so `compile()` fails there
    /// with [`Error::UnsupportedClause`].
    ///
    /// Since v0.3.0.
    pub fn add_index(mut self, index_name: &str) -> AlterTableAddIndexBuilder {
        self.node.add_index = Some(AddIndexNode {
            name: identifier(index_name),
            columns: Vec::new(),
            unique: false,
            using: None,
        });
        AlterTableAddIndexBuilder::from_parts(self.into_parts())
    }

    /// Writes `add constraint ... unique (...)`.
    ///
    /// Since v0.1.0.
    pub fn add_unique_constraint(self, constraint_name: &str, columns: impl IntoNames) -> AlterTableExecutor {
        self.add_unique_constraint_with(constraint_name, columns, |constraint| constraint)
    }

    /// Writes `add constraint ... unique (...)` and sets its options in the closure.
    ///
    /// Since v0.1.0.
    pub fn add_unique_constraint_with(
        self,
        constraint_name: &str,
        columns: impl IntoNames,
        build: impl FnOnce(UniqueConstraintBuilder) -> UniqueConstraintBuilder,
    ) -> AlterTableExecutor {
        self.add_constraint(Ok(unique_constraint(constraint_name, columns, build)))
    }

    /// Writes `add constraint ... check (...)`. A value is written into the SQL, since DDL takes
    /// no parameters; a list of values is an [`Error::InvalidImmediateValue`].
    ///
    /// Since v0.1.0.
    pub fn add_check_constraint(self, constraint_name: &str, check: Expression) -> AlterTableExecutor {
        self.add_constraint(check_constraint(constraint_name, check))
    }

    /// Writes `add constraint ... primary key (...)`.
    ///
    /// Since v0.1.0.
    pub fn add_primary_key_constraint(self, constraint_name: &str, columns: impl IntoNames) -> AlterTableExecutor {
        self.add_primary_key_constraint_with(constraint_name, columns, |constraint| constraint)
    }

    /// Writes `add constraint ... primary key (...)` and sets its options in the closure.
    ///
    /// Since v0.1.0.
    pub fn add_primary_key_constraint_with(
        self,
        constraint_name: &str,
        columns: impl IntoNames,
        build: impl FnOnce(PrimaryKeyConstraintBuilder) -> PrimaryKeyConstraintBuilder,
    ) -> AlterTableExecutor {
        self.add_constraint(Ok(primary_key_constraint(constraint_name, columns, build)))
    }

    /// Writes `add constraint ... foreign key (...) references ...`; the returned builder takes
    /// the actions and deferral options.
    ///
    /// Since v0.1.0.
    pub fn add_foreign_key_constraint(
        mut self,
        constraint_name: &str,
        columns: impl IntoNames,
        target_table: &str,
        target_columns: impl IntoNames,
    ) -> AlterTableAddForeignKeyConstraintBuilder {
        let constraint = foreign_key_constraint(constraint_name, columns, target_table, target_columns);
        let constraint = keep(&mut self.error, constraint).unwrap_or(ForeignKeyConstraintNode {
            columns: Vec::new(),
            references: crate::operation_node::ReferencesNode {
                table: placeholder_table(),
                columns: Vec::new(),
                on_delete: None,
                on_update: None,
            },
            on_delete: None,
            on_update: None,
            name: None,
            deferrable: None,
            initially_deferred: None,
        });
        AlterTableAddForeignKeyConstraintBuilder {
            context: self.context,
            node: self.node,
            constraint,
            error: self.error,
            query_id: self.query_id,
        }
    }

    /// Writes `drop constraint`; the returned builder takes `if_exists`, `cascade`, and `restrict`.
    ///
    /// Since v0.1.0.
    pub fn drop_constraint(mut self, constraint_name: &str) -> AlterTableDropConstraintBuilder {
        self.node.drop_constraint = Some(DropConstraintNode {
            constraint_name: identifier(constraint_name),
            if_exists: false,
            modifier: None,
        });
        AlterTableDropConstraintBuilder::from_parts(self.into_parts())
    }

    /// Writes `rename constraint ... to ...`.
    ///
    /// Since v0.1.0.
    pub fn rename_constraint(mut self, old_name: &str, new_name: &str) -> AlterTableExecutor {
        self.node.rename_constraint = Some(RenameConstraintNode {
            old_name: identifier(old_name),
            new_name: identifier(new_name),
        });
        AlterTableExecutor::from_parts(self.into_parts())
    }

    fn add_constraint(mut self, constraint: crate::Result<ConstraintNode>) -> AlterTableExecutor {
        if let Some(constraint) = keep(&mut self.error, constraint) {
            self.node.add_constraint = Some(AddConstraintNode { constraint });
        }
        AlterTableExecutor::from_parts(self.into_parts())
    }
}

impl AlterTableColumnAlteringBuilder {
    /// Adds an `alter column`; the closure picks the change.
    ///
    /// Since v0.1.0.
    pub fn alter_column(
        mut self,
        column: &str,
        alteration: impl FnOnce(AlterColumnBuilder) -> AlteredColumnBuilder,
    ) -> Self {
        let altered = alteration(AlterColumnBuilder::new(column)).into_node();
        if let Some(node) = keep(&mut self.error, altered) {
            self.node
                .column_alterations
                .push(AlterTableColumnAlterationNode::AlterColumn(node));
        }
        self
    }

    /// Adds a `drop column`.
    ///
    /// Since v0.1.0.
    pub fn drop_column(self, column: &str) -> Self {
        self.drop_column_with(column, |col| col)
    }

    /// Adds a `drop column` and sets its options in the closure.
    ///
    /// Since v0.1.0.
    pub fn drop_column_with(
        mut self,
        column: &str,
        build: impl FnOnce(DropColumnBuilder) -> DropColumnBuilder,
    ) -> Self {
        let builder = build(DropColumnBuilder {
            node: DropColumnNode {
                column: parse_column_name(column),
                if_exists: false,
            },
        });
        self.node
            .column_alterations
            .push(AlterTableColumnAlterationNode::DropColumn(builder.node));
        self
    }

    /// Adds a `rename column ... to ...`.
    ///
    /// Since v0.1.0.
    pub fn rename_column(mut self, column: &str, new_column: &str) -> Self {
        self.node
            .column_alterations
            .push(AlterTableColumnAlterationNode::RenameColumn(RenameColumnNode {
                column: parse_column_name(column),
                rename_to: parse_column_name(new_column),
            }));
        self
    }

    /// Adds an `add column` with no options.
    ///
    /// Since v0.1.0.
    pub fn add_column(self, column_name: &str, data_type: impl IntoDataType) -> Self {
        self.add_column_with(column_name, data_type, |col| col)
    }

    /// Adds an `add column` and sets its options in the closure.
    ///
    /// Since v0.1.0.
    pub fn add_column_with(
        mut self,
        column_name: &str,
        data_type: impl IntoDataType,
        build: impl FnOnce(ColumnDefinitionBuilder) -> ColumnDefinitionBuilder,
    ) -> Self {
        if let Some(column) = keep(&mut self.error, define_column(column_name, data_type, build)) {
            self.node
                .column_alterations
                .push(AlterTableColumnAlterationNode::AddColumn(Box::new(AddColumnNode { column })));
        }
        self
    }
}

impl AlterTableColumnAlteringBuilder {
    /// Adds a `modify column` with no options.
    ///
    /// Since v0.3.0.
    pub fn modify_column(self, column_name: &str, data_type: impl IntoDataType) -> Self {
        self.modify_column_with(column_name, data_type, |col| col)
    }

    /// Adds a `modify column` and sets its options in the closure.
    ///
    /// Since v0.3.0.
    pub fn modify_column_with(
        mut self,
        column_name: &str,
        data_type: impl IntoDataType,
        build: impl FnOnce(ColumnDefinitionBuilder) -> ColumnDefinitionBuilder,
    ) -> Self {
        if let Some(column) = keep(&mut self.error, define_column(column_name, data_type, build)) {
            self.node
                .column_alterations
                .push(AlterTableColumnAlterationNode::ModifyColumn(Box::new(ModifyColumnNode {
                    column,
                })));
        }
        self
    }
}

impl AlterTableAddIndexBuilder {
    fn index(&mut self) -> &mut AddIndexNode {
        // INVARIANT: `add_index` sets the node before this builder exists, and nothing clears it.
        self.node.add_index.as_mut().expect("add_index sets the node")
    }

    /// Makes the index `unique`.
    ///
    /// Since v0.3.0.
    pub fn unique(mut self) -> Self {
        self.index().unique = true;
        self
    }

    /// Adds a column, with an optional direction: `"first_name"` or `"first_name desc"`. Any other
    /// word after the name is an [`Error::InvalidOrderDirection`].
    ///
    /// Since v0.3.0.
    pub fn column(self, column: &str) -> Self {
        self.columns([column])
    }

    /// Adds columns, each as [`column`](Self::column) reads it.
    ///
    /// Since v0.3.0.
    pub fn columns(mut self, columns: impl IntoNames) -> Self {
        for column in columns.into_bare_names() {
            if let Some(column) = keep(&mut self.error, parse_ordered_column_name(&column)) {
                self.index().columns.push(column);
            }
        }
        self
    }

    /// Adds an expression as a column, as in `column_expr(sql::raw("(lower(last_name))"))`.
    ///
    /// Since v0.3.0.
    pub fn column_expr(mut self, expression: Expression) -> Self {
        if let Some(expression) = keep(&mut self.error, expression.into_node()) {
            self.index().columns.push(expression);
        }
        self
    }

    /// Adds `using <index type>`, such as `"btree"` or `"hash"`. The text goes into the SQL as it
    /// is, so it is a string literal or an `AssertSqlSafe` text.
    ///
    /// Since v0.3.0.
    pub fn using(mut self, index_type: impl IntoRawSql) -> Self {
        self.index().using = Some(RawNode::new(index_type, Vec::new()));
        self
    }
}

impl AlterTableDropConstraintBuilder {
    fn constraint(&mut self) -> Option<&mut DropConstraintNode> {
        self.node.drop_constraint.as_mut()
    }

    /// Adds `if exists`.
    ///
    /// Since v0.1.0.
    pub fn if_exists(mut self) -> Self {
        if let Some(constraint) = self.constraint() {
            constraint.if_exists = true;
        }
        self
    }

    /// Adds `cascade`.
    ///
    /// Since v0.1.0.
    pub fn cascade(mut self) -> Self {
        if let Some(constraint) = self.constraint() {
            constraint.modifier = Some(DropConstraintModifier::Cascade);
        }
        self
    }

    /// Adds `restrict`.
    ///
    /// Since v0.1.0.
    pub fn restrict(mut self) -> Self {
        if let Some(constraint) = self.constraint() {
            constraint.modifier = Some(DropConstraintModifier::Restrict);
        }
        self
    }
}
