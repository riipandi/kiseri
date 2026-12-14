//! Kysely's `update.test.ts`, for SQLite and Postgres: `ported 7 / skipped 18 of 25`.
//!
//! `set({ a, b })` with several columns is one `set` call per column here, and `set((eb) => ...)`
//! is `set_expr(column, |eb| ...)`, so the call differs and the SQL is the same. Kysely runs
//! "should update one row using an expression" on Postgres only; SQLite also has `||`, so both
//! dialects are checked.
//!
//! Skipped, with the feature each waits for:
//!
//! - `undefined` values, which a Rust call cannot hold: "should update one row while ignoring
//!   undefined values" (the same call as "should update one row")
//! - `from` and joins in an update: "should update one row with table alias in from clause",
//!   "should update some rows and join a table when `from` is called", "should update some rows
//!   and return joined rows when `returningAll` is used", "should update using a from clause and a
//!   join" (Postgres), "should update using a from clause and a join" (MSSQL)
//! - `order_by` and `limit` on an update: "should order and limit the amount of updated rows and
//!   return", "should order and limit the amount of updated rows"
//! - a list of tables in `update_table`, and many-column `set(object)` on a joined table:
//!   "should update joined table using set(column, value) function", "should update joined
//!   aliased table using set(column, value) function and", "should join expressions", "should
//!   update joined table using set(object) function"
//! - CTEs: "should create an update query that uses a CTE"
//! - `modify_end`: "modifyEnd should add arbitrary SQL to the end of the query"
//! - `top`, `output`, which only MSSQL has (no SQLite or Postgres expectation): "should update
//!   top", "should update top percent", "should update some rows and return updated rows when
//!   `output` is used", "should update rows using `from` and return target table values when
//!   `output` is used"

#[macro_use]
mod common;

use kiseri::sql;

use common::{expected, test_sql};

#[test]
fn should_update_one_row() {
    test_sql(
        |db| {
            db.update_table("wizard")
                .set("first_name", "Neville")
                .set("last_name", "Longbottom")
                .and_where("house_id", "=", 1)
                .compile()
        },
        expected(
            r#"update "wizard" set "first_name" = $1, "last_name" = $2 where "house_id" = $3"#,
            params!["Neville", "Longbottom", 1],
        ),
        expected(
            r#"update "wizard" set "first_name" = ?, "last_name" = ? where "house_id" = ?"#,
            params!["Neville", "Longbottom", 1],
        ),
    );
}

#[test]
fn should_update_one_row_using_the_key_value_variant_of_set_method() {
    test_sql(
        |db| {
            db.update_table("wizard")
                .set("first_name", "Neville")
                .set(sql::ref_("last_name"), "Longbottom")
                .set("house_id", sql::val(3))
                .and_where("house_id", "=", 1)
                .compile()
        },
        expected(
            r#"update "wizard" set "first_name" = $1, "last_name" = $2, "house_id" = $3 where "house_id" = $4"#,
            params!["Neville", "Longbottom", 3, 1],
        ),
        expected(
            r#"update "wizard" set "first_name" = ?, "last_name" = ?, "house_id" = ? where "house_id" = ?"#,
            params!["Neville", "Longbottom", 3, 1],
        ),
    );
}

#[test]
fn should_update_one_row_with_table_alias() {
    test_sql(
        |db| {
            db.update_table("wizard as w")
                .set("first_name", "Neville")
                .set("last_name", "Longbottom")
                .and_where("w.house_id", "=", 1)
                .compile()
        },
        expected(
            r#"update "wizard" as "w" set "first_name" = $1, "last_name" = $2 where "w"."house_id" = $3"#,
            params!["Neville", "Longbottom", 1],
        ),
        expected(
            r#"update "wizard" as "w" set "first_name" = ?, "last_name" = ? where "w"."house_id" = ?"#,
            params!["Neville", "Longbottom", 1],
        ),
    );
}

#[test]
fn should_update_one_row_using_a_subquery() {
    test_sql(
        |db| {
            db.update_table("wizard")
                .set(
                    "last_name",
                    db.select_from("spell")
                        .select("name")
                        .and_where_ref("wizard.id", "=", "wizard_id"),
                )
                .and_where("first_name", "=", "Hermione")
                .compile()
        },
        expected(
            concat!(
                r#"update "wizard" set "last_name" = "#,
                r#"(select "name" from "spell" where "wizard"."id" = "wizard_id") where "first_name" = $1"#,
            ),
            params!["Hermione"],
        ),
        expected(
            concat!(
                r#"update "wizard" set "last_name" = "#,
                r#"(select "name" from "spell" where "wizard"."id" = "wizard_id") where "first_name" = ?"#,
            ),
            params!["Hermione"],
        ),
    );
}

#[test]
fn should_update_one_row_using_an_expression() {
    test_sql(
        |db| {
            db.update_table("wizard")
                .set_expr("first_name", |eb| eb.cmp("first_name", "||", "2"))
                .and_where("first_name", "=", "Hermione")
                .compile()
        },
        expected(
            r#"update "wizard" set "first_name" = "first_name" || $1 where "first_name" = $2"#,
            params!["2", "Hermione"],
        ),
        expected(
            r#"update "wizard" set "first_name" = "first_name" || ? where "first_name" = ?"#,
            params!["2", "Hermione"],
        ),
    );
}

#[test]
fn should_update_one_row_using_a_column_expression_next_to_values() {
    test_sql(
        |db| {
            db.update_table("wizard")
                .set("house_id", 3)
                .set_expr("last_name", |eb| eb.ref_("first_name"))
                .set_expr("first_name", |eb| eb.val("Neville"))
                .compile()
        },
        expected(
            r#"update "wizard" set "house_id" = $1, "last_name" = "first_name", "first_name" = $2"#,
            params![3, "Neville"],
        ),
        expected(
            r#"update "wizard" set "house_id" = ?, "last_name" = "first_name", "first_name" = ?"#,
            params![3, "Neville"],
        ),
    );
}

#[test]
fn should_update_one_row_using_a_raw_expression() {
    test_sql(
        |db| {
            db.update_table("wizard")
                .set("last_name", sql::ref_("first_name"))
                .and_where("first_name", "=", "Hermione")
                .compile()
        },
        expected(
            r#"update "wizard" set "last_name" = "first_name" where "first_name" = $1"#,
            params!["Hermione"],
        ),
        expected(
            r#"update "wizard" set "last_name" = "first_name" where "first_name" = ?"#,
            params!["Hermione"],
        ),
    );
}

#[test]
fn should_update_some_rows_and_return_updated_rows_when_returning_is_used() {
    test_sql(
        |db| {
            db.update_table("wizard")
                .set("last_name", "Longbottom")
                .and_where("house_id", "=", 2)
                .returning(["first_name", "last_name"])
                .compile()
        },
        expected(
            r#"update "wizard" set "last_name" = $1 where "house_id" = $2 returning "first_name", "last_name""#,
            params!["Longbottom", 2],
        ),
        expected(
            r#"update "wizard" set "last_name" = ? where "house_id" = ? returning "first_name", "last_name""#,
            params!["Longbottom", 2],
        ),
    );
}
