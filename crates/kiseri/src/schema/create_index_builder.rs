//! Mirrors Kysely's `schema/create-index-builder.ts`.

use super::compile_methods;
use crate::expression::ExpressionBuilder;
use crate::operation_node::{
    CreateIndexNode, ExpressionNode, Op, OperationNodeTransformer, PrimitiveValueListNode, RawNode, RootNode,
    ValueNode, WhereNode,
};
use crate::parser::binary_operation_parser::{and_condition, parse_value_comparison};
use crate::parser::identifier;
use crate::parser::reference_parser::{IntoNames, IntoReference, parse_ordered_column_name};
use crate::parser::table_parser::parse_table;
use crate::parser::value_parser::IntoOperand;
use crate::query_builder::{QueryContext, keep};
use crate::query_id::QueryId;
use crate::sql::IntoRawSql;
use crate::{Error, Expression, Result};

/// Builds a `create index` statement.
///
/// A column is `"name"`, or `"name asc"` and `"name desc"` for a direction; an expression goes
/// through `column_expr`. The `and_where` condition of a partial index writes its values into the
/// SQL, since DDL takes no parameters.
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri_postgres::PostgresDialect;
///
/// let db = Kiseri::new(PostgresDialect::compile_only());
/// let query = db
///     .schema()
///     .create_index("wizard_house_index")
///     .unique()
///     .on("wizard")
///     .columns(["house_id", "last_name desc"])
///     .and_where("year", ">", 4)
///     .compile()?;
/// assert_eq!(
///     query.sql,
///     r#"create unique index "wizard_house_index" on "wizard" ("house_id", "last_name" desc) where "year" > 4"#
/// );
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct CreateIndexBuilder {
    context: QueryContext,
    node: CreateIndexNode,
    error: Option<Error>,
    query_id: QueryId,
}

/// Rewrites every value of a condition into an immediate one. A list of plain values has no
/// immediate form here and is reported through `lists`.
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

fn immediate(condition: ExpressionNode) -> Result<ExpressionNode> {
    let mut transformer = ImmediateValues { lists: false };
    let condition = transformer.transform_expression(condition);
    if transformer.lists {
        return Err(Error::InvalidImmediateValue {
            value: "a list of values".to_owned(),
        });
    }
    Ok(condition)
}

impl CreateIndexBuilder {
    pub(crate) fn new(context: QueryContext, index_name: &str) -> Self {
        Self {
            context,
            node: CreateIndexNode {
                name: identifier(index_name),
                table: None,
                columns: Vec::new(),
                unique: false,
                using: None,
                if_not_exists: false,
                where_: None,
                nulls_not_distinct: false,
            },
            error: None,
            query_id: QueryId::new(),
        }
    }

    /// Adds `if not exists`.
    ///
    /// Since v0.1.0.
    pub fn if_not_exists(mut self) -> Self {
        self.node.if_not_exists = true;
        self
    }

    /// Adds `unique`.
    ///
    /// Since v0.1.0.
    pub fn unique(mut self) -> Self {
        self.node.unique = true;
        self
    }

    /// Adds `nulls not distinct` (Postgres 15 and later).
    ///
    /// Since v0.1.0.
    pub fn nulls_not_distinct(mut self) -> Self {
        self.node.nulls_not_distinct = true;
        self
    }

    /// Sets the indexed table: `table` or `schema.table`.
    ///
    /// Since v0.1.0.
    pub fn on(mut self, table: &str) -> Self {
        if let Some(table) = keep(&mut self.error, parse_table(table)) {
            self.node.table = Some(table);
        }
        self
    }

    /// Adds a column, with an optional direction: `"first_name"` or `"first_name desc"`. Any
    /// other word after the name is an [`Error::InvalidOrderDirection`].
    ///
    /// Since v0.1.0.
    pub fn column(self, column: &str) -> Self {
        self.columns([column])
    }

    /// Adds columns, each as [`column`](Self::column) reads it.
    ///
    /// Since v0.1.0.
    pub fn columns(mut self, columns: impl IntoNames) -> Self {
        for column in columns.into_bare_names() {
            if let Some(column) = keep(&mut self.error, parse_ordered_column_name(&column)) {
                self.node.columns.push(column);
            }
        }
        self
    }

    /// Adds an expression as a column, as in `column_expr(sql::raw("(lower(last_name))"))`.
    ///
    /// Since v0.1.0.
    pub fn column_expr(mut self, expression: Expression) -> Self {
        if let Some(expression) = keep(&mut self.error, expression.into_node()) {
            self.node.columns.push(expression);
        }
        self
    }

    /// Adds `using <index type>`, such as `"gin"` or `"hash"`. The text goes into the SQL as it
    /// is, so it is a string literal or an `AssertSqlSafe` text.
    ///
    /// Since v0.1.0.
    pub fn using(mut self, index_type: impl IntoRawSql) -> Self {
        self.node.using = Some(RawNode::new(index_type, Vec::new()));
        self
    }

    /// Adds a condition `lhs op rhs` to the `where` clause of a partial index, joined to the
    /// earlier ones with `and`. The value is written into the SQL, not bound.
    ///
    /// Since v0.1.0.
    pub fn and_where(
        self,
        lhs: impl IntoReference,
        op: impl TryInto<Op, Error: Into<Error>>,
        rhs: impl IntoOperand,
    ) -> Self {
        let condition = parse_value_comparison(lhs, op, rhs);
        self.push_where(condition)
    }

    /// Adds the condition the closure builds, with its values written into the SQL.
    ///
    /// Since v0.1.0.
    pub fn and_where_expr(self, build: impl FnOnce(&ExpressionBuilder) -> Expression) -> Self {
        let condition = build(&ExpressionBuilder::new(self.context.clone())).into_node();
        self.push_where(condition)
    }

    fn push_where(mut self, condition: Result<ExpressionNode>) -> Self {
        if let Some(condition) = keep(&mut self.error, condition.and_then(immediate)) {
            let existing = self.node.where_.take().map(|n| n.where_);
            self.node.where_ = Some(WhereNode {
                where_: and_condition(existing, condition),
            });
        }
        self
    }

    fn root(&self) -> RootNode {
        RootNode::CreateIndex(Box::new(self.node.clone()))
    }
}

compile_methods!(CreateIndexBuilder);
