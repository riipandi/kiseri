//! The schema builders, as in Kysely's `schema/` folder: `create table`, `alter table`,
//! `drop table`, `create index`, and `drop index`.
//!
//! Every method takes the builder by value and returns it. A builder parses its input as it is
//! given and keeps the first error until `compile()` returns it, as the query builders do.
//!
//! Since v0.1.0.

mod alter_column_builder;
mod alter_table_builder;
mod column_definition_builder;
mod constraint_builders;
mod create_index_builder;
mod create_table_builder;
mod drop_index_builder;
mod drop_table_builder;
mod schema_module;

pub use alter_column_builder::{AlterColumnBuilder, AlteredColumnBuilder};
pub use alter_table_builder::{
    AlterTableAddForeignKeyConstraintBuilder, AlterTableBuilder, AlterTableColumnAlteringBuilder,
    AlterTableDropConstraintBuilder, AlterTableExecutor, DropColumnBuilder,
};
pub use column_definition_builder::ColumnDefinitionBuilder;
pub use constraint_builders::{ForeignKeyConstraintBuilder, PrimaryKeyConstraintBuilder, UniqueConstraintBuilder};
pub use create_index_builder::CreateIndexBuilder;
pub use create_table_builder::CreateTableBuilder;
pub use drop_index_builder::DropIndexBuilder;
pub use drop_table_builder::DropTableBuilder;
pub use schema_module::SchemaModule;

use crate::operation_node::{
    ExpressionNode, IdentifierNode, OperationNodeTransformer, PrimitiveValueListNode, SchemableIdentifierNode,
    TableNode, ValueNode,
};
use crate::{Error, Result};

/// Rewrites every value of a DDL expression into an immediate one. A list of plain values has no
/// immediate form here.
struct ImmediateValues {
    lists: bool,
}

impl OperationNodeTransformer for ImmediateValues {
    fn transform_value(&mut self, node: ValueNode) -> ValueNode {
        ValueNode {
            value: node.value,
            immediate: true,
        }
    }

    fn transform_primitive_value_list(&mut self, node: PrimitiveValueListNode) -> PrimitiveValueListNode {
        self.lists = true;
        node
    }
}

/// A DDL clause writes its values into the SQL, since a schema statement binds no parameters.
pub(crate) fn immediate(expression: ExpressionNode) -> Result<ExpressionNode> {
    let mut transformer = ImmediateValues { lists: false };
    let expression = transformer.transform_expression(expression);
    if transformer.lists {
        return Err(Error::InvalidImmediateValue {
            value: "a list of values".to_owned(),
        });
    }
    Ok(expression)
}

/// A table node for a builder whose table name did not parse; the builder holds the error and
/// `compile()` returns it before this node is read.
fn placeholder_table() -> TableNode {
    TableNode {
        table: SchemableIdentifierNode {
            schema: None,
            identifier: IdentifierNode { name: String::new() },
        },
    }
}

/// Adds `compile` and `execute` to a schema builder with `context`, `error`, and `query_id`
/// fields and a `root` method that returns its statement.
macro_rules! compile_methods {
    ($builder:ident) => {
        impl $builder {
            /// Compiles the statement to SQL text, or returns the first input error.
            ///
            /// Since v0.1.0.
            pub fn compile(&self) -> $crate::Result<$crate::CompiledQuery> {
                self.context.compile(&self.error, self.root(), self.query_id)
            }

            /// Compiles and runs the statement.
            ///
            /// Returns [`Error::NoDriver`](crate::Error::NoDriver) when the dialect is
            /// `compile_only()`.
            ///
            /// Since v0.1.0.
            pub async fn execute(&self) -> $crate::Result<()> {
                let query = self.compile()?;
                self.context.run(&query).await?;
                Ok(())
            }
        }
    };
}

pub(crate) use compile_methods;
