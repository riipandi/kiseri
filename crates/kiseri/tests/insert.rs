//! Kysely's `insert.test.ts`, for SQLite and Postgres: `ported 8 / skipped 15 of 23`.
//!
//! A TypeScript `undefined` value has no Rust form: the key is left out of the row, which is the
//! same insert. A row that leaves out a column another row names writes `default` on Postgres
//! and `null` on SQLite, as Kysely does.
//!
//! Skipped, with the feature each waits for:
//!
//! - expressions as values (subqueries, raw SQL): "should insert one row with complex values",
//!   "should insert one row with expressions"
//! - `values` tables: "should insert the result of a values expression"
//! - `undefined` values, which a Rust row cannot hold: "undefined values should be ignored" (the
//!   same call as "should insert one row")
//! - SQLite conflict modifiers: `should insert or ${action}`
//! - `ignore`, `on_conflict`, `on_duplicate_key_update`: "should insert one row and ignore
//!   conflicts using insert ignore", "... using `on conflict do nothing`", "... using `on conflict
//!   on constraint do nothing`", "should update instead of insert on conflict when using
//!   onDuplicateKeyUpdate", "... using `on conflict do update`", "... using `on conflict on
//!   constraint do update`", "... using `on conflict do update where`"
//! - `modify_end`: "modifyEnd should add arbitrary SQL to the end of the query"
//! - `top`, which only MSSQL has (no SQLite or Postgres expectation): "should insert top",
//!   "should insert top percent"

#[macro_use]
mod common;

use common::{expected, test_sql};

#[test]
fn should_insert_one_row() {
    test_sql(
        |db| {
            db.insert_into("wizard")
                .values([
                    ("first_name", "Neville".into()),
                    ("last_name", "Longbottom".into()),
                    ("house_id", 3.into()),
                ])
                .compile()
        },
        expected(
            r#"insert into "wizard" ("first_name", "last_name", "house_id") values ($1, $2, $3)"#,
            params!["Neville", "Longbottom", 3],
        ),
        expected(
            r#"insert into "wizard" ("first_name", "last_name", "house_id") values (?, ?, ?)"#,
            params!["Neville", "Longbottom", 3],
        ),
    );
}

#[test]
fn should_insert_one_row_with_default_values() {
    test_sql(
        |db| db.insert_into("wizard").default_values().compile(),
        expected(r#"insert into "wizard" default values"#, params![]),
        expected(r#"insert into "wizard" default values"#, params![]),
    );
}

#[test]
fn should_insert_multiple_rows() {
    test_sql(
        |db| {
            db.insert_into("wizard")
                .values([
                    [
                        ("first_name", "Neville".into()),
                        ("last_name", "Longbottom".into()),
                        ("house_id", 3.into()),
                    ],
                    [
                        ("first_name", "Luna".into()),
                        ("last_name", "Lovegood".into()),
                        ("house_id", 3.into()),
                    ],
                ])
                .compile()
        },
        expected(
            r#"insert into "wizard" ("first_name", "last_name", "house_id") values ($1, $2, $3), ($4, $5, $6)"#,
            params!["Neville", "Longbottom", 3, "Luna", "Lovegood", 3],
        ),
        expected(
            r#"insert into "wizard" ("first_name", "last_name", "house_id") values (?, ?, ?), (?, ?, ?)"#,
            params!["Neville", "Longbottom", 3, "Luna", "Lovegood", 3],
        ),
    );
}

#[test]
fn should_insert_multiple_rows_while_falling_back_to_default_values_in_partial_rows_missing_columns() {
    test_sql(
        |db| {
            db.insert_into("wizard")
                .values(vec![
                    vec![("first_name", "Neville".into()), ("house_id", 3.into())],
                    vec![
                        ("first_name", "Luna".into()),
                        ("last_name", "Lovegood".into()),
                        ("middle_name", "Pandora".into()),
                        ("house_id", 3.into()),
                    ],
                ])
                .compile()
        },
        expected(
            concat!(
                r#"insert into "wizard" ("first_name", "house_id", "last_name", "middle_name") "#,
                r#"values ($1, $2, default, default), ($3, $4, $5, $6)"#,
            ),
            params!["Neville", 3, "Luna", 3, "Lovegood", "Pandora"],
        ),
        expected(
            concat!(
                r#"insert into "wizard" ("first_name", "house_id", "last_name", "middle_name") "#,
                r#"values (?, ?, null, null), (?, ?, ?, ?)"#,
            ),
            params!["Neville", 3, "Luna", 3, "Lovegood", "Pandora"],
        ),
    );
}

#[test]
fn should_insert_multiple_rows_while_falling_back_to_default_values_in_partial_rows_undefined_columns() {
    // Kysely's second row sets `last_name` and `middle_name` to `undefined`; here the keys are absent.
    test_sql(
        |db| {
            db.insert_into("wizard")
                .values(vec![
                    vec![
                        ("first_name", "Luna".into()),
                        ("last_name", "Lovegood".into()),
                        ("middle_name", "Pandora".into()),
                        ("house_id", 3.into()),
                    ],
                    vec![("first_name", "Neville".into()), ("house_id", 3.into())],
                ])
                .compile()
        },
        expected(
            concat!(
                r#"insert into "wizard" ("first_name", "last_name", "middle_name", "house_id") "#,
                r#"values ($1, $2, $3, $4), ($5, default, default, $6)"#,
            ),
            params!["Luna", "Lovegood", "Pandora", 3, "Neville", 3],
        ),
        expected(
            concat!(
                r#"insert into "wizard" ("first_name", "last_name", "middle_name", "house_id") "#,
                r#"values (?, ?, ?, ?), (?, null, null, ?)"#,
            ),
            params!["Luna", "Lovegood", "Pandora", 3, "Neville", 3],
        ),
    );
}

#[test]
fn should_insert_multiple_rows_while_falling_back_to_default_values_in_partial_rows_different_shapes_edge_case() {
    // Kysely's rows also carry a `children: undefined` key; here it is absent.
    test_sql(
        |db| {
            db.insert_into("wizard")
                .values(vec![
                    vec![("house_id", 1.into()), ("patronus", "stag".into())],
                    vec![("house_id", 1.into())],
                ])
                .compile()
        },
        expected(
            r#"insert into "wizard" ("house_id", "patronus") values ($1, $2), ($3, default)"#,
            params![1, "stag", 1],
        ),
        expected(
            r#"insert into "wizard" ("house_id", "patronus") values (?, ?), (?, null)"#,
            params![1, "stag", 1],
        ),
    );
}

#[test]
fn should_insert_multiple_rows_while_falling_back_to_default_values_in_partial_rows_undefined_missing_columns() {
    // Kysely's second row sets `middle_name` to `undefined`; here the key is absent.
    test_sql(
        |db| {
            db.insert_into("wizard")
                .values(vec![
                    vec![
                        ("first_name", "Neville".into()),
                        ("middle_name", "Pandora".into()),
                        ("house_id", 3.into()),
                    ],
                    vec![
                        ("first_name", "Luna".into()),
                        ("last_name", "Lovegood".into()),
                        ("house_id", 3.into()),
                    ],
                ])
                .compile()
        },
        expected(
            concat!(
                r#"insert into "wizard" ("first_name", "middle_name", "house_id", "last_name") "#,
                r#"values ($1, $2, $3, default), ($4, default, $5, $6)"#,
            ),
            params!["Neville", "Pandora", 3, "Luna", 3, "Lovegood"],
        ),
        expected(
            concat!(
                r#"insert into "wizard" ("first_name", "middle_name", "house_id", "last_name") "#,
                r#"values (?, ?, ?, null), (?, null, ?, ?)"#,
            ),
            params!["Neville", "Pandora", 3, "Luna", 3, "Lovegood"],
        ),
    );
}

#[test]
fn should_insert_the_result_of_a_select_query() {
    test_sql(
        |db| {
            db.insert_into("alumnus")
                .columns(["first_name", "status"])
                .expression(
                    db.select_from("wizard")
                        .select("first_name")
                        .select_expr(|eb| [eb.val("graduated").as_("status")]),
                )
                .compile()
        },
        expected(
            r#"insert into "alumnus" ("first_name", "status") select "first_name", $1 as "status" from "wizard""#,
            params!["graduated"],
        ),
        expected(
            r#"insert into "alumnus" ("first_name", "status") select "first_name", ? as "status" from "wizard""#,
            params!["graduated"],
        ),
    );
}

#[test]
fn expression_and_values_replace_each_other() {
    test_sql(
        |db| {
            db.insert_into("alumnus")
                .columns("first_name")
                .values([("first_name", "Cedric".into())])
                .expression(db.select_from("wizard").select("first_name"))
                .compile()
        },
        expected(
            r#"insert into "alumnus" ("first_name") select "first_name" from "wizard""#,
            params![],
        ),
        expected(
            r#"insert into "alumnus" ("first_name") select "first_name" from "wizard""#,
            params![],
        ),
    );
    test_sql(
        |db| {
            db.insert_into("alumnus")
                .expression(db.select_from("wizard").select("first_name"))
                .values([("first_name", "Cedric".into())])
                .compile()
        },
        expected(r#"insert into "alumnus" ("first_name") values ($1)"#, params!["Cedric"]),
        expected(r#"insert into "alumnus" ("first_name") values (?)"#, params!["Cedric"]),
    );
}

#[test]
fn an_insert_from_a_select_returns_rows_and_binds_in_order() {
    test_sql(
        |db| {
            db.insert_into("alumnus")
                .columns("first_name")
                .expression(
                    db.select_from("wizard")
                        .select("first_name")
                        .and_where("house_id", "=", 1),
                )
                .returning("id")
                .compile()
        },
        expected(
            r#"insert into "alumnus" ("first_name") select "first_name" from "wizard" where "house_id" = $1 returning "id""#,
            params![1],
        ),
        expected(
            r#"insert into "alumnus" ("first_name") select "first_name" from "wizard" where "house_id" = ? returning "id""#,
            params![1],
        ),
    );
}
