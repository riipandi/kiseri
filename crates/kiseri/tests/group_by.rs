//! Kysely's `group-by.test.ts`, for SQLite and Postgres: `ported 4 / skipped 2 of 6`.
//!
//! Each case selects the raw `max(first_name)` aliased as `max_first_name`. Kysely writes the
//! column and the raw SQL in one array; here they are a `select` call and a `select_expr` call,
//! in the same order. Skipped, with the feature each waits for:
//!
//! - a group key that is raw SQL or a subquery (`group_by` takes column names): "group by a raw
//!   expression", "group by a sub query"

#[macro_use]
mod common;

use common::{expected, test_sql};
use kiseri::sql;

#[test]
fn group_by_one_column() {
    let sql_text = r#"select "house_id", max(first_name) as "max_first_name" from "wizard" group by "house_id" order by "house_id""#;
    test_sql(
        |db| {
            db.select_from("wizard")
                .select("house_id")
                .select_expr(|_| [sql::raw("max(first_name)").as_("max_first_name")])
                .group_by("house_id")
                .order_by("house_id")
                .compile()
        },
        expected(sql_text, params![]),
        expected(sql_text, params![]),
    );
}

#[test]
fn group_by_selection() {
    let sql_text =
        r#"select "house_id" as "h", max(first_name) as "max_first_name" from "wizard" group by "h" order by "h""#;
    test_sql(
        |db| {
            db.select_from("wizard")
                .select("house_id as h")
                .select_expr(|_| [sql::raw("max(first_name)").as_("max_first_name")])
                .group_by("h")
                .order_by("h")
                .compile()
        },
        expected(sql_text, params![]),
        expected(sql_text, params![]),
    );
}

#[test]
fn group_by_two_columns() {
    let sql_text = r#"select "house_id", max(first_name) as "max_first_name" from "wizard" group by "house_id", "id" order by "house_id""#;
    test_sql(
        |db| {
            db.select_from("wizard")
                .select("house_id")
                .select_expr(|_| [sql::raw("max(first_name)").as_("max_first_name")])
                .group_by(["house_id", "id"])
                .order_by("house_id")
                .compile()
        },
        expected(sql_text, params![]),
        expected(sql_text, params![]),
    );
}

#[test]
fn group_by_a_reference() {
    let sql_text = r#"select "house_id", max(first_name) as "max_first_name" from "wizard" group by "wizard"."house_id" order by "house_id" asc"#;
    test_sql(
        |db| {
            db.select_from("wizard")
                .select("house_id")
                .select_expr(|_| [sql::raw("max(first_name)").as_("max_first_name")])
                .group_by("wizard.house_id")
                .order_by(("house_id", "asc"))
                .compile()
        },
        expected(sql_text, params![]),
        expected(sql_text, params![]),
    );
}
