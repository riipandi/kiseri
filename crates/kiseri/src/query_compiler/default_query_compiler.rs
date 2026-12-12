//! Mirrors Kysely's `query-compiler/default-query-compiler.ts`, for the node kinds this crate has.
//!
//! Kysely keeps the SQL being written in fields of the compiler and resets them on each
//! `compileQuery`. Here the hooks live on a stateless trait, and each compile writes into a
//! private `Printer`, so one compiler serves any number of concurrent calls.

use std::fmt::Write as _;
use std::mem;

use super::{CompiledQuery, QueryCompiler};
use crate::error::{Error, Result};
use crate::operation_node::*;
use crate::query_id::QueryId;
use crate::value::Value;

/// The SQL every dialect shares, with the hooks a dialect overrides.
///
/// Implement this for a unit struct and override a hook, as a Kysely dialect extends
/// `DefaultQueryCompiler`: the type then compiles through [`QueryCompiler`]. With no override the
/// output uses `$1, $2, ...` placeholders and `"` around identifiers.
///
/// Since v0.1.0.
pub trait DefaultQueryCompiler {
    /// The text before an identifier.
    fn get_left_identifier_wrapper(&self) -> &'static str {
        "\""
    }

    /// The text after an identifier.
    fn get_right_identifier_wrapper(&self) -> &'static str {
        "\""
    }

    /// The placeholder for the parameter just added; `parameter_number` counts from 1.
    fn get_current_parameter_placeholder(&self, parameter_number: usize) -> String {
        format!("${parameter_number}")
    }

    /// Escapes an identifier by doubling each wrapper character in it.
    ///
    /// A dialect that overrides the wrappers keeps this contract: the result, between the
    /// wrappers, is one identifier whatever the input holds.
    fn sanitize_identifier(&self, identifier: &str) -> String {
        let left = self.get_left_identifier_wrapper();
        let right = self.get_right_identifier_wrapper();
        let mut sanitized = String::with_capacity(identifier.len());
        let mut buffer = [0; 4];
        for c in identifier.chars() {
            sanitized.push(c);
            let c: &str = c.encode_utf8(&mut buffer);
            if c == left {
                sanitized.push_str(left);
            } else if c == right {
                sanitized.push_str(right);
            }
        }
        sanitized
    }

    /// Escapes text for a single-quoted string literal by doubling each `'`.
    fn sanitize_string_literal(&self, value: &str) -> String {
        value.replace('\'', "''")
    }

    /// Writes a value into the SQL text instead of binding it.
    ///
    /// Text is quoted through [`DefaultQueryCompiler::sanitize_string_literal`]. Bytes, floats
    /// that are not finite, and the JSON, UUID, and date variants have no literal form and return
    /// [`Error::InvalidImmediateValue`].
    fn append_immediate_value(&self, sql: &mut String, value: &Value) -> Result<()> {
        match value {
            Value::Null => sql.push_str("null"),
            Value::Bool(v) => sql.push_str(if *v { "true" } else { "false" }),
            Value::I64(v) => {
                let _ = write!(sql, "{v}");
            }
            Value::F64(v) if v.is_finite() => {
                let _ = write!(sql, "{v}");
            }
            Value::Text(v) => {
                sql.push('\'');
                sql.push_str(&self.sanitize_string_literal(v));
                sql.push('\'');
            }
            // Bytes, non-finite floats, and the feature-gated variants have no literal form.
            _ => {
                return Err(Error::InvalidImmediateValue {
                    value: format!("{value:?}"),
                });
            }
        }
        Ok(())
    }

    /// Writes the `default` keyword of an insert row.
    fn visit_default_insert_value(&self, sql: &mut String) {
        sql.push_str("default");
    }
}

impl<T: DefaultQueryCompiler + Send + Sync> QueryCompiler for T {
    fn compile_query(&self, node: &RootNode, query_id: QueryId) -> Result<CompiledQuery> {
        let mut printer = Printer {
            hooks: self,
            sql: String::new(),
            parameters: Vec::new(),
            parent: Parent::Root,
        };
        printer.root(node)?;
        Ok(CompiledQuery {
            sql: printer.sql,
            parameters: printer.parameters,
            query: node.clone(),
            query_id,
        })
    }
}

/// The node that is about to visit the next expression. A query wraps itself in parentheses
/// unless it is the root or sits in a place that already has them, as Kysely's `parentNode` does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Parent {
    Root,
    Parens,
    Raw,
    Other,
}

struct Printer<'a, C: ?Sized> {
    hooks: &'a C,
    sql: String,
    parameters: Vec<Value>,
    parent: Parent,
}

impl<C: DefaultQueryCompiler + ?Sized> Printer<'_, C> {
    fn append(&mut self, text: &str) {
        self.sql.push_str(text);
    }

    // Each node consumes the parent mark before it visits a child, so a child sees only the mark
    // its direct parent set.
    fn take_parent(&mut self) -> Parent {
        mem::replace(&mut self.parent, Parent::Other)
    }

    fn append_value(&mut self, value: &Value) {
        self.parameters.push(value.clone());
        let placeholder = self.hooks.get_current_parameter_placeholder(self.parameters.len());
        self.append(&placeholder);
    }

    fn list<T>(
        &mut self,
        items: &[T],
        separator: &str,
        mut each: impl FnMut(&mut Self, &T) -> Result<()>,
    ) -> Result<()> {
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                self.append(separator);
            }
            each(self, item)?;
        }
        Ok(())
    }

    fn root(&mut self, node: &RootNode) -> Result<()> {
        let parent = self.take_parent();
        match node {
            RootNode::Select(n) => self.select_query(n, parent),
            RootNode::Insert(n) => self.insert_query(n, parent),
            RootNode::Update(n) => self.update_query(n, parent),
            RootNode::Delete(n) => self.delete_query(n, parent),
            RootNode::Raw(n) => self.raw(n),
        }
    }

    fn expression(&mut self, node: &ExpressionNode) -> Result<()> {
        let parent = self.take_parent();
        match node {
            ExpressionNode::Alias(n) => self.alias(n),
            ExpressionNode::And(n) => {
                self.expression(&n.left)?;
                self.append(" and ");
                self.expression(&n.right)
            }
            ExpressionNode::Or(n) => {
                self.expression(&n.left)?;
                self.append(" or ");
                self.expression(&n.right)
            }
            ExpressionNode::Parens(n) => {
                self.append("(");
                self.parent = Parent::Parens;
                self.expression(&n.node)?;
                self.append(")");
                Ok(())
            }
            ExpressionNode::BinaryOperation(n) => self.binary_operation(n),
            ExpressionNode::UnaryOperation(n) => self.unary_operation(n),
            ExpressionNode::Value(n) => self.value(n),
            ExpressionNode::ValueList(n) => {
                self.append("(");
                self.list(&n.values, ", ", |s, v| s.expression(v))?;
                self.append(")");
                Ok(())
            }
            ExpressionNode::PrimitiveValueList(n) => {
                self.primitive_value_list(n);
                Ok(())
            }
            ExpressionNode::Reference(n) => self.reference(n),
            ExpressionNode::Column(n) => {
                self.identifier(&n.column);
                Ok(())
            }
            ExpressionNode::Identifier(n) => {
                self.identifier(n);
                Ok(())
            }
            ExpressionNode::Table(n) => {
                self.table(n);
                Ok(())
            }
            ExpressionNode::SelectAll(_) => {
                self.append("*");
                Ok(())
            }
            ExpressionNode::DefaultInsertValue(_) => {
                self.hooks.visit_default_insert_value(&mut self.sql);
                Ok(())
            }
            ExpressionNode::Raw(n) => self.raw(n),
            ExpressionNode::SelectQuery(n) => self.select_query(n, parent),
        }
    }

    fn select_query(&mut self, node: &SelectQueryNode, parent: Parent) -> Result<()> {
        if node.selections.is_empty() {
            return Err(Error::EmptySelection {
                table: node
                    .from
                    .as_ref()
                    .and_then(|from| from.froms.first())
                    .map(table_name)
                    .unwrap_or_default(),
            });
        }
        let wrap = !matches!(parent, Parent::Root | Parent::Parens);
        if wrap {
            self.append("(");
        }
        self.append("select ");
        for modifier in &node.front_modifiers {
            self.append(match modifier.modifier {
                SelectModifier::Distinct => "distinct ",
            });
        }
        self.list(&node.selections, ", ", |s, n| s.selection(n))?;
        if let Some(from) = &node.from {
            self.append(" ");
            self.from(from)?;
        }
        if !node.joins.is_empty() {
            self.append(" ");
            self.list(&node.joins, " ", |s, n| s.join(n))?;
        }
        if let Some(n) = &node.where_ {
            self.append(" ");
            self.where_(n)?;
        }
        if let Some(n) = &node.group_by {
            self.append(" group by ");
            self.list(&n.items, ", ", |s, item| s.expression(&item.group_by))?;
        }
        if let Some(n) = &node.having {
            self.append(" having ");
            self.expression(&n.having)?;
        }
        if let Some(n) = &node.order_by {
            self.append(" order by ");
            self.list(&n.items, ", ", |s, item| s.order_by_item(item))?;
        }
        if let Some(n) = &node.limit {
            self.append(" limit ");
            self.expression(&n.limit)?;
        }
        if let Some(n) = &node.offset {
            self.append(" offset ");
            self.expression(&n.offset)?;
        }
        if wrap {
            self.append(")");
        }
        Ok(())
    }

    fn insert_query(&mut self, node: &InsertQueryNode, parent: Parent) -> Result<()> {
        if !node.default_values && node.values.as_ref().is_none_or(|v| v.values.is_empty()) {
            return Err(Error::EmptyInsert {
                table: node.into.as_ref().map(|t| schemable_name(&t.table)).unwrap_or_default(),
            });
        }
        let wrap = !matches!(parent, Parent::Root | Parent::Parens | Parent::Raw);
        if wrap {
            self.append("(");
        }
        self.append("insert");
        if let Some(into) = &node.into {
            self.append(" into ");
            self.table(into);
        }
        if !node.columns.is_empty() {
            self.append(" (");
            self.list(&node.columns, ", ", |s, c| {
                s.identifier(&c.column);
                Ok(())
            })?;
            self.append(")");
        }
        if let Some(values) = &node.values {
            self.append(" values ");
            self.list(&values.values, ", ", |s, item| match item {
                ValuesItemNode::ValueList(n) => {
                    s.append("(");
                    s.list(&n.values, ", ", |s, v| s.expression(v))?;
                    s.append(")");
                    Ok(())
                }
                ValuesItemNode::PrimitiveValueList(n) => {
                    s.primitive_value_list(n);
                    Ok(())
                }
            })?;
        }
        if node.default_values {
            self.append(" default values");
        }
        if let Some(n) = &node.returning {
            self.append(" ");
            self.returning(n)?;
        }
        if wrap {
            self.append(")");
        }
        Ok(())
    }

    fn update_query(&mut self, node: &UpdateQueryNode, parent: Parent) -> Result<()> {
        if node.updates.is_empty() {
            return Err(Error::EmptyUpdate {
                table: node.table.as_ref().map(table_name).unwrap_or_default(),
            });
        }
        let wrap = !matches!(parent, Parent::Root | Parent::Parens | Parent::Raw);
        if wrap {
            self.append("(");
        }
        self.append("update ");
        if let Some(table) = &node.table {
            self.expression(table)?;
            self.append(" ");
        }
        self.append("set ");
        self.list(&node.updates, ", ", |s, n| {
            s.expression(&n.column)?;
            s.append(" = ");
            s.expression(&n.value)
        })?;
        if let Some(n) = &node.where_ {
            self.append(" ");
            self.where_(n)?;
        }
        if let Some(n) = &node.returning {
            self.append(" ");
            self.returning(n)?;
        }
        if wrap {
            self.append(")");
        }
        Ok(())
    }

    fn delete_query(&mut self, node: &DeleteQueryNode, parent: Parent) -> Result<()> {
        let wrap = !matches!(parent, Parent::Root | Parent::Parens | Parent::Raw);
        if wrap {
            self.append("(");
        }
        self.append("delete ");
        self.from(&node.from)?;
        if let Some(n) = &node.where_ {
            self.append(" ");
            self.where_(n)?;
        }
        if let Some(n) = &node.returning {
            self.append(" ");
            self.returning(n)?;
        }
        if wrap {
            self.append(")");
        }
        Ok(())
    }

    fn from(&mut self, node: &FromNode) -> Result<()> {
        self.append("from ");
        self.list(&node.froms, ", ", |s, n| s.expression(n))
    }

    fn where_(&mut self, node: &WhereNode) -> Result<()> {
        self.append("where ");
        self.expression(&node.where_)
    }

    fn returning(&mut self, node: &ReturningNode) -> Result<()> {
        self.append("returning ");
        self.list(&node.selections, ", ", |s, n| s.selection(n))
    }

    fn join(&mut self, node: &JoinNode) -> Result<()> {
        self.append(match node.join_type {
            JoinType::InnerJoin => "inner join",
            JoinType::LeftJoin => "left join",
            JoinType::RightJoin => "right join",
            JoinType::FullJoin => "full join",
            JoinType::CrossJoin => "cross join",
        });
        self.append(" ");
        self.expression(&node.table)?;
        if let Some(on) = &node.on {
            self.append(" on ");
            self.expression(&on.on)?;
        }
        Ok(())
    }

    fn order_by_item(&mut self, node: &OrderByItemNode) -> Result<()> {
        self.expression(&node.order_by)?;
        if let Some(direction) = &node.direction {
            self.append(" ");
            self.raw(direction)?;
        }
        Ok(())
    }

    fn selection(&mut self, node: &SelectionNode) -> Result<()> {
        match &node.selection {
            SelectionNodeChild::Reference(n) => self.reference(n),
            SelectionNodeChild::Column(n) => {
                self.identifier(&n.column);
                Ok(())
            }
            SelectionNodeChild::Alias(n) => self.alias(n),
            SelectionNodeChild::SelectAll(_) => {
                self.append("*");
                Ok(())
            }
        }
    }

    fn alias(&mut self, node: &AliasNode) -> Result<()> {
        self.expression(&node.node)?;
        self.append(" as ");
        self.identifier(&node.alias);
        Ok(())
    }

    fn reference(&mut self, node: &ReferenceNode) -> Result<()> {
        if let Some(table) = &node.table {
            self.table(table);
            self.append(".");
        }
        match &node.column {
            ReferenceColumn::Column(n) => self.identifier(&n.column),
            ReferenceColumn::SelectAll(_) => self.append("*"),
        }
        Ok(())
    }

    fn table(&mut self, node: &TableNode) {
        if let Some(schema) = &node.table.schema {
            self.identifier(schema);
            self.append(".");
        }
        self.identifier(&node.table.identifier);
    }

    fn identifier(&mut self, node: &IdentifierNode) {
        let hooks = self.hooks;
        self.sql.push_str(hooks.get_left_identifier_wrapper());
        let name = hooks.sanitize_identifier(&node.name);
        self.sql.push_str(&name);
        self.sql.push_str(hooks.get_right_identifier_wrapper());
    }

    fn value(&mut self, node: &ValueNode) -> Result<()> {
        if node.immediate {
            self.hooks.append_immediate_value(&mut self.sql, &node.value)
        } else {
            self.append_value(&node.value);
            Ok(())
        }
    }

    fn primitive_value_list(&mut self, node: &PrimitiveValueListNode) {
        self.append("(");
        for (i, value) in node.values.iter().enumerate() {
            if i > 0 {
                self.append(", ");
            }
            self.append_value(value);
        }
        self.append(")");
    }

    fn raw(&mut self, node: &RawNode) -> Result<()> {
        for (i, fragment) in node.sql_fragments().iter().enumerate() {
            self.append(fragment);
            if let Some(parameter) = node.parameters().get(i) {
                self.parent = Parent::Raw;
                self.expression(parameter)?;
            }
        }
        Ok(())
    }

    fn operator(&mut self, node: &OperatorNode) -> Result<()> {
        match &node.operator {
            Op::Custom(raw) => self.raw(raw),
            op => {
                self.append(op.as_str().unwrap_or_default());
                Ok(())
            }
        }
    }

    fn binary_operation(&mut self, node: &BinaryOperationNode) -> Result<()> {
        // The node keeps what the caller wrote; the rewrite happens only in the output.
        // `x in ()` is invalid SQL on Postgres and `x = null` is never true.
        let empty_list = match &*node.right_operand {
            ExpressionNode::ValueList(n) => n.values.is_empty(),
            ExpressionNode::PrimitiveValueList(n) => n.values.is_empty(),
            _ => false,
        };
        match &node.operator.operator {
            Op::In if empty_list => {
                self.append("1 = 0");
                return Ok(());
            }
            Op::NotIn if empty_list => {
                self.append("1 = 1");
                return Ok(());
            }
            _ => {}
        }
        if matches!(&*node.right_operand, ExpressionNode::Value(v) if v.value == Value::Null) {
            let null_test = match &node.operator.operator {
                Op::Eq | Op::DoubleEq => Some(" is null"),
                Op::NotEq | Op::LtGt => Some(" is not null"),
                _ => None,
            };
            if let Some(null_test) = null_test {
                self.expression(&node.left_operand)?;
                self.append(null_test);
                return Ok(());
            }
        }
        self.expression(&node.left_operand)?;
        self.append(" ");
        self.operator(&node.operator)?;
        self.append(" ");
        self.expression(&node.right_operand)
    }

    fn unary_operation(&mut self, node: &UnaryOperationNode) -> Result<()> {
        self.operator(&node.operator)?;
        if node.operator.operator != Op::Minus {
            self.append(" ");
        }
        self.expression(&node.operand)
    }
}

fn schemable_name(node: &SchemableIdentifierNode) -> String {
    match &node.schema {
        Some(schema) => format!("{}.{}", schema.name, node.identifier.name),
        None => node.identifier.name.clone(),
    }
}

/// The table name of a `from` entry or an update target, for an error message.
fn table_name(node: &ExpressionNode) -> String {
    match node {
        ExpressionNode::Table(t) => schemable_name(&t.table),
        ExpressionNode::Alias(a) => table_name(&a.node),
        _ => String::new(),
    }
}
