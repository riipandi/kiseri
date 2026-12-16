//! Mirrors Kysely's `helpers/sqlite.ts`: a subquery or a list of expressions as JSON, so one
//! query reads a parent row with its children.
//!
//! SQLite has no row-to-JSON function, so the two `_from` helpers rebuild the key list from the
//! subquery's selections with `json_object`. They accept only named selections (a column, a
//! `table.column`, or an alias): `select_all` and `table.*` fail with
//! [`Error::InvalidReference`], because the keys cannot be known. The result is JSON text:
//! read it as a `String`, or parse it yourself.
//!
//! Since v0.1.0.

use kiseri::operation_node::{ExpressionNode, ReferenceColumn, SelectionNodeChild};
use kiseri::{Error, Expression, Result, sql};

/// The pieces written one after the other, with no separator.
fn concat(parts: impl IntoIterator<Item = Expression>) -> Expression {
    sql::join(parts, sql::raw(""))
}

/// `'key', "table"."key", ...`: the arguments of `json_object` for the columns `query` selects,
/// read through `table`, the alias the query gets in the `from` clause.
fn json_object_args(query: &Expression, table: &str) -> Result<Vec<Expression>> {
    let ExpressionNode::SelectQuery(select) = query.to_operation_node()? else {
        return Err(Error::InvalidReference {
            reference: "a subquery that is not a select".to_owned(),
        });
    };
    let mut args = Vec::new();
    for selection in &select.selections {
        let name = match &selection.selection {
            SelectionNodeChild::Reference(reference) => match &reference.column {
                ReferenceColumn::Column(column) => &column.column.name,
                ReferenceColumn::SelectAll(_) => return Err(select_all()),
            },
            SelectionNodeChild::Column(column) => &column.column.name,
            SelectionNodeChild::Alias(alias) => &alias.alias.name,
            SelectionNodeChild::SelectAll(_) => return Err(select_all()),
        };
        // `select("wizard.*")` names a column `*`, which is `select_all` by another spelling.
        if name == "*" {
            return Err(select_all());
        }
        if !args.is_empty() {
            args.push(sql::raw(", "));
        }
        args.extend([sql::val(name.clone()), sql::raw(", "), sql::id([table, name.as_str()])]);
    }
    Ok(args)
}

fn select_all() -> Error {
    Error::InvalidReference {
        reference: "*: the SQLite JSON helpers need named selections, not `select_all`".to_owned(),
    }
}

fn from_query(head: &'static str, table: &'static str, tail: &'static str, query: Expression) -> Result<Expression> {
    let mut parts = vec![sql::raw(head)];
    parts.extend(json_object_args(&query, table)?);
    let alias = if table == "agg" { " as agg)" } else { " as obj)" };
    parts.extend([sql::raw(tail), query, sql::raw(alias)]);
    Ok(concat(parts))
}

/// The rows of `query` as a JSON array of objects, `'[]'` when there are none:
/// `(select coalesce(json_group_array(json_object('id', "agg"."id", ...)), '[]') from (query) as agg)`.
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri_sqlite::SqliteDialect;
/// use kiseri_sqlite::helpers::json_array_from;
///
/// # fn main() -> kiseri::Result<()> {
/// let db = Kiseri::new(SqliteDialect::compile_only());
/// let wizards = db
///     .select_from("wizard")
///     .select(["id", "first_name"])
///     .and_where_ref("wizard.house_id", "=", "house.id");
/// let wizards_json = json_array_from(wizards)?;
/// let query = db
///     .select_from("house")
///     .select("name")
///     .select_expr(|_| [wizards_json.as_("wizards")])
///     .compile()?;
/// assert_eq!(
///     query.sql,
///     concat!(
///         r#"select "name", (select coalesce(json_group_array(json_object(?, "agg"."id", ?, "agg"."first_name")), '[]') "#,
///         r#"from (select "id", "first_name" from "wizard" where "wizard"."house_id" = "house"."id") as agg) "#,
///         r#"as "wizards" from "house""#,
///     )
/// );
/// # Ok(())
/// # }
/// ```
///
/// A query that selects `*` is an [`Error::InvalidReference`], returned here because the keys are
/// read when the helper is called.
///
/// Since v0.1.0.
pub fn json_array_from(query: impl Into<Expression>) -> Result<Expression> {
    from_query(
        "(select coalesce(json_group_array(json_object(",
        "agg",
        ")), '[]') from ",
        query.into(),
    )
}

/// The first row of `query` as a JSON object:
/// `(select json_object('id', "obj"."id", ...) from (query) as obj)`. A query that selects `*` is
/// an [`Error::InvalidReference`], as for [`json_array_from`].
///
/// Since v0.1.0.
pub fn json_object_from(query: impl Into<Expression>) -> Result<Expression> {
    from_query("(select json_object(", "obj", ") from ", query.into())
}

/// A JSON object built from `entries`, each a key and the expression that gives its value:
/// `json_object(?, expression, ...)`. The key is bound as a parameter; Kysely writes it as a
/// literal.
///
/// Since v0.1.0.
pub fn json_build_object<K: AsRef<str>>(entries: impl IntoIterator<Item = (K, Expression)>) -> Expression {
    let mut parts = vec![sql::raw("json_object(")];
    for (i, (key, value)) in entries.into_iter().enumerate() {
        if i > 0 {
            parts.push(sql::raw(", "));
        }
        parts.extend([sql::val(key.as_ref().to_owned()), sql::raw(", "), value]);
    }
    parts.push(sql::raw(")"));
    concat(parts)
}
