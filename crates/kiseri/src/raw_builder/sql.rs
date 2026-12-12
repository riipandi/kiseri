//! Mirrors Kysely's `raw-builder/sql.ts`, without the template tag.
//!
//! [`raw`] puts text into the SQL as written, so it takes only a string literal or text the caller
//! marks with [`AssertSqlSafe`]. Everything else here goes through the usual rules: [`val`] binds,
//! [`id`], [`ref_`], and [`table`] quote, and [`lit`] writes numbers, booleans, and `null`.
//!
//! Since v0.1.0.

use crate::expression::Expression;
use crate::operation_node::{ExpressionNode, IdentifierNode, RawNode};
use crate::parser::reference_parser::{IntoNames, parse_string_reference};
use crate::parser::table_parser::parse_table;
use crate::parser::value_parser::{IntoOperand, parse_safe_immediate_value};
use crate::{Result, Value};

/// Marks text as safe to put into SQL as written: the caller promises it holds no input from a
/// user.
///
/// ```
/// use kiseri::sql::{self, AssertSqlSafe};
///
/// let table = String::from("wizard");
/// let expression = sql::raw(AssertSqlSafe(format!("count(*) over (partition by {table}.house_id)")));
/// # let _ = expression;
/// ```
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssertSqlSafe<T>(pub T);

/// What [`raw`] accepts: a `&'static str` or an [`AssertSqlSafe`] text.
///
/// A `String` is rejected on purpose, so a dynamic string cannot reach the SQL without the
/// caller saying it is safe.
///
/// Since v0.1.0.
pub trait IntoRawSql {
    /// The SQL text.
    fn into_raw_sql(self) -> String;
}

impl IntoRawSql for &'static str {
    fn into_raw_sql(self) -> String {
        self.to_owned()
    }
}

impl<T: Into<String>> IntoRawSql for AssertSqlSafe<T> {
    fn into_raw_sql(self) -> String {
        self.0.into()
    }
}

/// SQL text written as given. The text is never escaped or checked: a string literal is safe,
/// and any other text needs [`AssertSqlSafe`].
///
/// ```
/// use kiseri::sql;
///
/// let expression = sql::raw("now()");
/// # let _ = expression;
/// ```
///
/// A `String` does not compile:
///
/// ```compile_fail
/// let text = String::from("now()");
/// kiseri::sql::raw(text);
/// ```
///
/// Since v0.1.0.
pub fn raw(sql: impl IntoRawSql) -> Expression {
    Expression::new(ExpressionNode::Raw(RawNode {
        sql_fragments: vec![sql.into_raw_sql()],
        parameters: Vec::new(),
    }))
}

/// A quoted identifier; several names are joined with dots, as in `id(["hogwarts", "wizard"])`.
///
/// Since v0.1.0.
pub fn id(names: impl IntoNames) -> Expression {
    let names = names.into_names();
    let mut fragments = vec![String::from("."); names.len() + 1];
    fragments[0].clear();
    if let Some(last) = fragments.last_mut() {
        last.clear();
    }
    let parameters = names
        .into_iter()
        .map(|name| ExpressionNode::Identifier(IdentifierNode { name }))
        .collect();
    Expression::new(ExpressionNode::Raw(RawNode {
        sql_fragments: fragments,
        parameters,
    }))
}

/// A column reference, quoted: `column`, `table.column`, or `schema.table.column`.
///
/// Since v0.1.0.
pub fn ref_(reference: &str) -> Expression {
    with_child(parse_string_reference(reference).map(ExpressionNode::Reference))
}

/// A table name, quoted: `table` or `schema.table`.
///
/// Since v0.1.0.
pub fn table(table: &str) -> Expression {
    with_child(parse_table(table).map(ExpressionNode::Table))
}

/// A value bound as a parameter.
///
/// Since v0.1.0.
pub fn val(value: impl IntoOperand) -> Expression {
    with_child(value.into_operand())
}

/// A number, boolean, or `null` written into the SQL text. Text and bytes are not accepted;
/// use [`val`] to bind them.
///
/// Since v0.1.0.
pub fn lit(value: impl Into<Value>) -> Expression {
    with_child(parse_safe_immediate_value(value.into()))
}

/// The items separated by `separator`, each item bound as a parameter unless it is an
/// [`Expression`]. Kysely defaults the separator to `, `; here it is always given:
/// `join(items, sql::raw(", "))`.
///
/// Since v0.1.0.
pub fn join<T: IntoOperand>(items: impl IntoIterator<Item = T>, separator: Expression) -> Expression {
    let separator = separator.into_node();
    let nodes = items
        .into_iter()
        .enumerate()
        .try_fold(Vec::new(), |mut nodes, (i, item)| {
            if i > 0 {
                nodes.push(separator.clone()?);
            }
            nodes.push(item.into_operand()?);
            Ok(nodes)
        });
    Expression::from_result(nodes.map(|nodes| {
        ExpressionNode::Raw(RawNode {
            sql_fragments: vec![String::new(); nodes.len() + 1],
            parameters: nodes,
        })
    }))
}

fn with_child(child: Result<ExpressionNode>) -> Expression {
    Expression::from_result(child.map(|child| {
        ExpressionNode::Raw(RawNode {
            sql_fragments: vec![String::new(), String::new()],
            parameters: vec![child],
        })
    }))
}
