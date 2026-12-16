//! Mirrors Kysely's `helpers/postgres.ts`: a subquery or a list of expressions as JSON, so one
//! query reads a parent row with its children.
//!
//! Each function returns an [`Expression`] for `select_expr` (after `as_`) or any other place an
//! expression stands. The result is a `json` value: read it as [`Value::Json`](kiseri::Value)
//! with the `json` feature on.
//!
//! Since v0.1.0.

use kiseri::{Expression, sql};

/// The pieces written one after the other, with no separator.
fn concat(parts: impl IntoIterator<Item = Expression>) -> Expression {
    sql::join(parts, sql::raw(""))
}

/// The rows of `query` as a JSON array of objects, `[]` when there are none:
/// `(select coalesce(json_agg(agg), '[]') from (query) as agg)`.
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri_postgres::PostgresDialect;
/// use kiseri_postgres::helpers::json_array_from;
///
/// # fn main() -> kiseri::Result<()> {
/// let db = Kiseri::new(PostgresDialect::compile_only());
/// let wizards = db
///     .select_from("wizard")
///     .select(["id", "first_name"])
///     .and_where_ref("wizard.house_id", "=", "house.id");
/// let query = db
///     .select_from("house")
///     .select("name")
///     .select_expr(|_| [json_array_from(wizards).as_("wizards")])
///     .compile()?;
/// assert_eq!(
///     query.sql,
///     concat!(
///         r#"select "name", (select coalesce(json_agg(agg), '[]') from "#,
///         r#"(select "id", "first_name" from "wizard" where "wizard"."house_id" = "house"."id") as agg) "#,
///         r#"as "wizards" from "house""#,
///     )
/// );
/// # Ok(())
/// # }
/// ```
///
/// Since v0.1.0.
pub fn json_array_from(query: impl Into<Expression>) -> Expression {
    concat([
        sql::raw("(select coalesce(json_agg(agg), '[]') from "),
        query.into(),
        sql::raw(" as agg)"),
    ])
}

/// The first row of `query` as a JSON object, or `null` when there is none:
/// `(select to_json(obj) from (query) as obj)`.
///
/// Since v0.1.0.
pub fn json_object_from(query: impl Into<Expression>) -> Expression {
    concat([
        sql::raw("(select to_json(obj) from "),
        query.into(),
        sql::raw(" as obj)"),
    ])
}

/// A JSON object built from `entries`, each a key and the expression that gives its value:
/// `json_build_object(cast($1 as text), expression, ...)`. The key is bound as a parameter, cast
/// to text so Postgres can type it; Kysely writes it as a literal.
///
/// ```
/// use kiseri::{Kiseri, sql};
/// use kiseri_postgres::PostgresDialect;
/// use kiseri_postgres::helpers::json_build_object;
///
/// # fn main() -> kiseri::Result<()> {
/// let db = Kiseri::new(PostgresDialect::compile_only());
/// let query = db
///     .select_from("wizard")
///     .select_expr(|_| {
///         [json_build_object([("first", sql::ref_("first_name")), ("last", sql::ref_("last_name"))]).as_("name")]
///     })
///     .compile()?;
/// assert_eq!(
///     query.sql,
///     concat!(
///         r#"select json_build_object(cast($1 as text), "first_name", cast($2 as text), "last_name") "#,
///         r#"as "name" from "wizard""#,
///     )
/// );
/// # Ok(())
/// # }
/// ```
///
/// Since v0.1.0.
pub fn json_build_object<K: AsRef<str>>(entries: impl IntoIterator<Item = (K, Expression)>) -> Expression {
    let mut parts = vec![sql::raw("json_build_object(")];
    for (i, (key, value)) in entries.into_iter().enumerate() {
        if i > 0 {
            parts.push(sql::raw(", "));
        }
        parts.extend([
            sql::raw("cast("),
            sql::val(key.as_ref().to_owned()),
            sql::raw(" as text), "),
            value,
        ]);
    }
    parts.push(sql::raw(")"));
    concat(parts)
}
