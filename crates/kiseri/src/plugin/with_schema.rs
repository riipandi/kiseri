//! Mirrors Kysely's `plugin/with-schema/`.

use std::collections::HashSet;

use super::Plugin;
use crate::operation_node::{
    AggregateFunctionNode, DeleteQueryNode, ExpressionNode, FunctionNode, IdentifierNode, InsertQueryNode,
    MergeQueryNode, OperationNodeTransformer, ReferencesNode, RootNode, SchemableIdentifierNode, SelectQueryNode,
    TableNode, UpdateQueryNode, WithNode, delete_query_children, insert_query_children, merge_query_children,
    select_query_children, update_query_children,
};
use crate::query_id::QueryId;

/// Writes `schema` in front of every table a query names, as Kysely's `WithSchemaPlugin` does:
/// `from "wizard"` becomes `from "hogwarts"."wizard"`, and so do the tables of joins, `into`,
/// `update`, `using`, the references of a foreign key, and the table part of a column reference
/// (`"wizard"."id"`). A table that already has a schema keeps it, an alias is not touched, and
/// a name a `with` clause defines is not a table, so it is left alone.
///
/// The schema is quoted as an identifier. SQLite has no schemas: there the name must be an
/// attached database.
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri::plugin::WithSchema;
/// use kiseri_postgres::PostgresDialect;
///
/// let db = Kiseri::new(PostgresDialect::compile_only()).with_plugin(WithSchema::new("hogwarts"));
/// let query = db
///     .select_from("wizard as w")
///     .inner_join("house", "house.id", "w.house_id")
///     .select(["w.first_name", "house.name"])
///     .compile()?;
/// assert_eq!(
///     query.sql,
///     concat!(
///         r#"select "w"."first_name", "hogwarts"."house"."name" from "hogwarts"."wizard" as "w" "#,
///         r#"inner join "hogwarts"."house" on "hogwarts"."house"."id" = "w"."house_id""#,
///     )
/// );
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// [`Kiseri::with_schema`](crate::Kiseri::with_schema) registers it first.
///
/// Since v0.1.0.
#[derive(Clone, Debug)]
pub struct WithSchema {
    schema: String,
}

impl WithSchema {
    /// Creates the plugin for `schema`.
    ///
    /// Since v0.1.0.
    pub fn new(schema: impl Into<String>) -> Self {
        Self { schema: schema.into() }
    }
}

impl Plugin for WithSchema {
    fn transform_query(&self, _query_id: QueryId, node: RootNode) -> RootNode {
        let mut transformer = WithSchemaTransformer {
            schema: &self.schema,
            tables: HashSet::new(),
            ctes: HashSet::new(),
        };
        // The query kinds scope their own tables as they are entered (a subquery only qualifies
        // its own tables), the schema statements are only ever the root.
        let tables = match &node {
            RootNode::CreateTable(n) => table_names(Some(&n.table)),
            RootNode::AlterTable(n) => table_names(Some(&n.table)),
            RootNode::DropTable(n) => table_names(Some(&n.table)),
            RootNode::CreateIndex(n) => table_names(n.table.as_ref()),
            RootNode::DropIndex(n) => {
                let mut names = table_names(n.table.as_ref());
                names.push(n.name.identifier.name.clone());
                names
            }
            _ => Vec::new(),
        };
        transformer.tables.extend(tables);
        transformer.transform_root(node)
    }
}

fn table_names(table: Option<&TableNode>) -> Vec<String> {
    table
        .map(|table| table.table.identifier.name.clone())
        .into_iter()
        .collect()
}

/// The table a `from`, `join`, `using`, or `update` position names: a table, or a table with an
/// alias. A subquery names none.
fn table_expression(node: &ExpressionNode, names: &mut Vec<String>) {
    match node {
        ExpressionNode::Table(table) => names.extend(table_names(Some(table))),
        ExpressionNode::Alias(alias) => table_expression(&alias.node, names),
        _ => {}
    }
}

fn cte_names(with: Option<&WithNode>) -> Vec<String> {
    with.map(|with| {
        with.expressions
            .iter()
            .map(|expression| expression.name.table.table.identifier.name.clone())
            .collect()
    })
    .unwrap_or_default()
}

/// Functions whose table argument is the row of the table, not its name.
fn is_schemaless_function(name: &str) -> bool {
    matches!(name, "json_agg" | "to_json")
}

/// A table with no schema, written bare or through `sql::table`, which wraps it in raw SQL with
/// no text of its own.
fn is_bare_table(node: &ExpressionNode) -> bool {
    match node {
        ExpressionNode::Table(table) => table.table.schema.is_none(),
        ExpressionNode::Raw(raw) => {
            raw.sql_fragments().iter().all(String::is_empty)
                && matches!(raw.parameters(), [only] if is_bare_table(only))
        }
        _ => false,
    }
}

struct WithSchemaTransformer<'a> {
    schema: &'a str,
    /// The tables to qualify while the tree below the current query node is rebuilt.
    tables: HashSet<String>,
    /// The names defined by the `with` clauses above the current node.
    ctes: HashSet<String>,
}

impl WithSchemaTransformer<'_> {
    /// Adds the tables and common table expressions a query node declares and returns the ones
    /// that were new, so leaving the node removes only those.
    fn enter(&mut self, ctes: Vec<String>, tables: Vec<String>) -> (Vec<String>, Vec<String>) {
        let ctes: Vec<String> = ctes.into_iter().filter(|name| self.ctes.insert(name.clone())).collect();
        let tables: Vec<String> = tables
            .into_iter()
            .filter(|name| !self.ctes.contains(name) && self.tables.insert(name.clone()))
            .collect();
        (ctes, tables)
    }

    fn leave(&mut self, (ctes, tables): (Vec<String>, Vec<String>)) {
        for name in &tables {
            self.tables.remove(name);
        }
        for name in &ctes {
            self.ctes.remove(name);
        }
    }

    /// Transforms the arguments of a function, leaving a table argument of a schemaless function
    /// as written.
    fn arguments(&mut self, func: &str, arguments: Vec<ExpressionNode>) -> Vec<ExpressionNode> {
        arguments
            .into_iter()
            .map(|argument| {
                if is_schemaless_function(func) && is_bare_table(&argument) {
                    argument
                } else {
                    self.transform_expression(argument)
                }
            })
            .collect()
    }
}

impl OperationNodeTransformer for WithSchemaTransformer<'_> {
    fn transform_select_query(&mut self, node: SelectQueryNode) -> SelectQueryNode {
        let mut tables = Vec::new();
        for from in node.from.iter().flat_map(|from| &from.froms) {
            table_expression(from, &mut tables);
        }
        for join in &node.joins {
            table_expression(&join.table, &mut tables);
        }
        let scope = self.enter(cte_names(node.with.as_ref()), tables);
        let node = select_query_children(self, node);
        self.leave(scope);
        node
    }

    fn transform_insert_query(&mut self, node: InsertQueryNode) -> InsertQueryNode {
        let scope = self.enter(cte_names(node.with.as_ref()), table_names(node.into.as_ref()));
        let node = insert_query_children(self, node);
        self.leave(scope);
        node
    }

    fn transform_update_query(&mut self, node: UpdateQueryNode) -> UpdateQueryNode {
        let mut tables = Vec::new();
        if let Some(table) = &node.table {
            table_expression(table, &mut tables);
        }
        for from in node.from.iter().flat_map(|from| &from.froms) {
            table_expression(from, &mut tables);
        }
        for join in &node.joins {
            table_expression(&join.table, &mut tables);
        }
        let scope = self.enter(cte_names(node.with.as_ref()), tables);
        let node = update_query_children(self, node);
        self.leave(scope);
        node
    }

    fn transform_delete_query(&mut self, node: DeleteQueryNode) -> DeleteQueryNode {
        let mut tables = Vec::new();
        for from in &node.from.froms {
            table_expression(from, &mut tables);
        }
        for using in node.using.iter().flat_map(|using| &using.tables) {
            table_expression(using, &mut tables);
        }
        for join in &node.joins {
            table_expression(&join.table, &mut tables);
        }
        let scope = self.enter(cte_names(node.with.as_ref()), tables);
        let node = delete_query_children(self, node);
        self.leave(scope);
        node
    }

    fn transform_merge_query(&mut self, node: MergeQueryNode) -> MergeQueryNode {
        let mut tables = Vec::new();
        table_expression(&node.into, &mut tables);
        table_expression(&node.using.table, &mut tables);
        let scope = self.enter(cte_names(node.with.as_ref()), tables);
        let node = merge_query_children(self, node);
        self.leave(scope);
        node
    }

    fn transform_schemable_identifier(&mut self, node: SchemableIdentifierNode) -> SchemableIdentifierNode {
        let qualify = node.schema.is_none() && self.tables.contains(&node.identifier.name);
        SchemableIdentifierNode {
            schema: if qualify {
                Some(IdentifierNode {
                    name: self.schema.to_owned(),
                })
            } else {
                node.schema.map(|n| self.transform_identifier(n))
            },
            identifier: self.transform_identifier(node.identifier),
        }
    }

    fn transform_references(&mut self, node: ReferencesNode) -> ReferencesNode {
        let mut table = self.transform_table(node.table);
        table.table.schema.get_or_insert_with(|| IdentifierNode {
            name: self.schema.to_owned(),
        });
        ReferencesNode {
            table,
            columns: node.columns.into_iter().map(|n| self.transform_column(n)).collect(),
            on_delete: node.on_delete,
            on_update: node.on_update,
        }
    }

    fn transform_function(&mut self, node: FunctionNode) -> FunctionNode {
        FunctionNode {
            arguments: self.arguments(&node.func, node.arguments),
            func: node.func,
        }
    }

    fn transform_aggregate_function(&mut self, node: AggregateFunctionNode) -> AggregateFunctionNode {
        AggregateFunctionNode {
            aggregated: self.arguments(&node.func, node.aggregated),
            func: node.func,
            distinct: node.distinct,
            order_by: node.order_by.map(|n| self.transform_order_by(n)),
            within_group: node.within_group.map(|n| self.transform_order_by(n)),
            filter: node.filter.map(|n| self.transform_where(n)),
            over: node.over.map(|n| self.transform_over(n)),
        }
    }
}
