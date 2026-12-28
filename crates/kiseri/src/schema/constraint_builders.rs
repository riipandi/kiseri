//! Mirrors Kysely's `schema/{primary-key,unique,foreign-key,check}-constraint-builder.ts`.

use super::immediate;
use crate::operation_node::{
    CheckConstraintNode, ColumnNode, ConstraintNode, ForeignKeyConstraintNode, OnModifyForeignAction,
    PrimaryKeyConstraintNode, ReferencesNode, UniqueConstraintNode,
};
use crate::parser::identifier;
use crate::parser::reference_parser::{IntoNames, parse_column_name};
use crate::parser::table_parser::parse_table;
use crate::{Expression, Result};

/// Adds `deferrable`, `not_deferrable`, `initially_deferred`, and `initially_immediate` to a
/// constraint builder whose `constraint` method returns the node.
macro_rules! deferrable_methods {
    ($builder:ident) => {
        impl $builder {
            /// Adds `deferrable`.
            ///
            /// Since v0.1.0.
            pub fn deferrable(mut self) -> Self {
                self.constraint().deferrable = Some(true);
                self
            }

            /// Adds `not deferrable`.
            ///
            /// Since v0.1.0.
            pub fn not_deferrable(mut self) -> Self {
                self.constraint().deferrable = Some(false);
                self
            }

            /// Adds `initially deferred`.
            ///
            /// Since v0.1.0.
            pub fn initially_deferred(mut self) -> Self {
                self.constraint().initially_deferred = Some(true);
                self
            }

            /// Adds `initially immediate`.
            ///
            /// Since v0.1.0.
            pub fn initially_immediate(mut self) -> Self {
                self.constraint().initially_deferred = Some(false);
                self
            }
        }
    };
}

/// Adds `on_delete` and `on_update` to a builder whose `constraint` method returns the foreign key
/// node.
macro_rules! foreign_key_action_methods {
    ($builder:ident) => {
        impl $builder {
            /// Adds `on delete <action>`.
            ///
            /// Since v0.1.0.
            pub fn on_delete(mut self, action: OnModifyForeignAction) -> Self {
                self.constraint().on_delete = Some(action);
                self
            }

            /// Adds `on update <action>`.
            ///
            /// Since v0.1.0.
            pub fn on_update(mut self, action: OnModifyForeignAction) -> Self {
                self.constraint().on_update = Some(action);
                self
            }
        }
    };
}

pub(super) use deferrable_methods;
pub(super) use foreign_key_action_methods;

fn column_nodes(columns: impl IntoNames) -> Vec<ColumnNode> {
    columns
        .into_bare_names()
        .iter()
        .map(|name| parse_column_name(name))
        .collect()
}

/// Builds the options of a `primary key` constraint.
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct PrimaryKeyConstraintBuilder {
    node: PrimaryKeyConstraintNode,
}

impl PrimaryKeyConstraintBuilder {
    fn constraint(&mut self) -> &mut PrimaryKeyConstraintNode {
        &mut self.node
    }
}

deferrable_methods!(PrimaryKeyConstraintBuilder);

/// Builds the options of a `unique` constraint.
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct UniqueConstraintBuilder {
    node: UniqueConstraintNode,
}

impl UniqueConstraintBuilder {
    fn constraint(&mut self) -> &mut UniqueConstraintNode {
        &mut self.node
    }

    /// Adds `nulls not distinct` (Postgres 15 and later).
    ///
    /// Since v0.1.0.
    pub fn nulls_not_distinct(mut self) -> Self {
        self.node.nulls_not_distinct = true;
        self
    }
}

deferrable_methods!(UniqueConstraintBuilder);

/// Builds the options of a `foreign key` constraint.
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct ForeignKeyConstraintBuilder {
    node: ForeignKeyConstraintNode,
}

impl ForeignKeyConstraintBuilder {
    fn constraint(&mut self) -> &mut ForeignKeyConstraintNode {
        &mut self.node
    }
}

deferrable_methods!(ForeignKeyConstraintBuilder);
foreign_key_action_methods!(ForeignKeyConstraintBuilder);

pub(crate) fn primary_key_constraint(
    name: &str,
    columns: impl IntoNames,
    build: impl FnOnce(PrimaryKeyConstraintBuilder) -> PrimaryKeyConstraintBuilder,
) -> ConstraintNode {
    let builder = build(PrimaryKeyConstraintBuilder {
        node: PrimaryKeyConstraintNode {
            columns: column_nodes(columns),
            name: Some(identifier(name)),
            deferrable: None,
            initially_deferred: None,
        },
    });
    ConstraintNode::PrimaryKey(builder.node)
}

pub(crate) fn unique_constraint(
    name: &str,
    columns: impl IntoNames,
    build: impl FnOnce(UniqueConstraintBuilder) -> UniqueConstraintBuilder,
) -> ConstraintNode {
    let builder = build(UniqueConstraintBuilder {
        node: UniqueConstraintNode {
            columns: column_nodes(columns),
            name: Some(identifier(name)),
            nulls_not_distinct: false,
            deferrable: None,
            initially_deferred: None,
        },
    });
    ConstraintNode::Unique(builder.node)
}

pub(crate) fn check_constraint(name: &str, expression: Expression) -> Result<ConstraintNode> {
    Ok(ConstraintNode::Check(CheckConstraintNode {
        expression: immediate(expression.into_node()?)?,
        name: Some(identifier(name)),
    }))
}

pub(crate) fn foreign_key_constraint(
    name: &str,
    columns: impl IntoNames,
    target_table: &str,
    target_columns: impl IntoNames,
) -> Result<ForeignKeyConstraintNode> {
    Ok(ForeignKeyConstraintNode {
        columns: column_nodes(columns),
        references: ReferencesNode {
            table: parse_table(target_table)?,
            columns: column_nodes(target_columns),
            on_delete: None,
            on_update: None,
        },
        on_delete: None,
        on_update: None,
        name: Some(identifier(name)),
        deferrable: None,
        initially_deferred: None,
    })
}

pub(crate) fn foreign_key_builder(node: ForeignKeyConstraintNode) -> ForeignKeyConstraintBuilder {
    ForeignKeyConstraintBuilder { node }
}

pub(crate) fn into_foreign_key_node(builder: ForeignKeyConstraintBuilder) -> ForeignKeyConstraintNode {
    builder.node
}
