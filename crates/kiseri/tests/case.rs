//! Kysely's `case.test.ts`, for SQLite and Postgres: `ported 9 / skipped 0 of 9`.
//!
//! Kysely's `case(value)` is `case_value(value)`, `when(expression)` is `when_expr(|eb| ..)`, and
//! `then(expression)` is `then_expr(expression)`, so the calls differ and the SQL is the same.
//! Kysely writes `sql.lit('Mr.')` for a text literal, which the `sql::lit` helper here does not
//! write (it takes numbers, booleans, and null), so those cases use `sql::raw("'Mr.'")`. Kysely's
//! `person` is `wizard`, `gender` is `house_id`, and `marital_status` is `year`.

#[macro_use]
mod common;

use common::{dialects, expected, lines, test_error, test_sql};
use kiseri::{Error, Value, sql};

#[test]
fn should_execute_a_query_with_a_case_when_then_end_operator() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| [eb.case().when("house_id", "=", 1).then("Gryffindor").end().as_("title")])
                .compile()
        },
        expected(
            r#"select case when "house_id" = $1 then $2 end as "title" from "wizard""#,
            params![1, "Gryffindor"],
        ),
        expected(
            r#"select case when "house_id" = ? then ? end as "title" from "wizard""#,
            params![1, "Gryffindor"],
        ),
    );
}

#[test]
fn should_execute_a_query_with_a_case_when_then_ref_end_operator() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [eb.case()
                        .when("house_id", "=", 1)
                        .then_ref("first_name")
                        .end()
                        .as_("title")]
                })
                .compile()
        },
        expected(
            r#"select case when "house_id" = $1 then "first_name" end as "title" from "wizard""#,
            params![1],
        ),
        expected(
            r#"select case when "house_id" = ? then "first_name" end as "title" from "wizard""#,
            params![1],
        ),
    );
}

#[test]
fn should_execute_a_query_with_a_case_value_when_then_end_operator() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| [eb.case_value("house_id").when(1).then("Gryffindor").end().as_("title")])
                .compile()
        },
        expected(
            r#"select case "house_id" when $1 then $2 end as "title" from "wizard""#,
            params![1, "Gryffindor"],
        ),
        expected(
            r#"select case "house_id" when ? then ? end as "title" from "wizard""#,
            params![1, "Gryffindor"],
        ),
    );
}

#[test]
fn should_execute_a_query_with_a_case_when_then_when_then_end_operator() {
    let text = lines(&[
        r#"select case when "house_id" = @1 then 'Gryffindor'"#,
        r#"when "house_id" = @2 then 'Slytherin'"#,
        r#"end as "title" from "wizard""#,
    ]);
    let (postgres, sqlite) = dialects(&text);
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [eb.case()
                        .when_expr(|eb| eb.cmp("house_id", "=", 1))
                        .then_expr(sql::raw("'Gryffindor'"))
                        .when_expr(|eb| eb.cmp("house_id", "=", 2))
                        .then_expr(sql::raw("'Slytherin'"))
                        .end()
                        .as_("title")]
                })
                .compile()
        },
        expected(&postgres, params![1, 2]),
        expected(&sqlite, params![1, 2]),
    );
}

#[test]
fn should_execute_a_query_with_a_case_value_when_then_when_then_end_operator() {
    let text = lines(&[
        r#"select case "house_id" when 1 then 'Gryffindor'"#,
        r#"when 2 then 'Slytherin'"#,
        r#"end as "title" from "wizard""#,
    ]);
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [eb.case_value("house_id")
                        .when(eb.lit(1))
                        .then_expr(sql::raw("'Gryffindor'"))
                        .when(eb.lit(2))
                        .then_expr(sql::raw("'Slytherin'"))
                        .end()
                        .as_("title")]
                })
                .compile()
        },
        expected(&text, params![]),
        expected(&text, params![]),
    );
}

#[test]
fn should_execute_a_query_with_a_case_when_then_when_then_else_end_operator() {
    let text = lines(&[
        r#"select case when "house_id" = @1 then @2"#,
        r#"when "house_id" = @3 then @4"#,
        r#"else null end as "title" from "wizard""#,
    ]);
    let (postgres, sqlite) = dialects(&text);
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [eb.case()
                        .when("house_id", "=", 1)
                        .then("Gryffindor")
                        .when("house_id", "=", 2)
                        .then("Slytherin")
                        .else_(Value::Null)
                        .end()
                        .as_("title")]
                })
                .compile()
        },
        expected(&postgres, params![1, "Gryffindor", 2, "Slytherin"]),
        expected(&sqlite, params![1, "Gryffindor", 2, "Slytherin"]),
    );
}

#[test]
fn should_execute_a_query_with_a_case_value_when_then_when_then_nested_case_end_operator() {
    let (postgres, sqlite) = dialects(&lines(&[
        r#"select case "house_id" when @1 then @2"#,
        r#"when @3 then"#,
        r#"case when ("year" = @4 or"#,
        r#""year" is null) then @5"#,
        r#"else @6 end"#,
        r#"end as "title" from "wizard""#,
    ]));
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [eb.case_value("house_id")
                        .when(1)
                        .then("Gryffindor")
                        .when(2)
                        .then_expr(
                            eb.case()
                                .when_expr(|eb| eb.or([eb.cmp("year", "=", 5), eb.cmp("year", "is", None::<i32>)]))
                                .then("Prefect")
                                .else_("Student")
                                .end(),
                        )
                        .end()
                        .as_("title")]
                })
                .compile()
        },
        expected(&postgres, params![1, "Gryffindor", 2, 5, "Prefect", "Student"]),
        expected(&sqlite, params![1, "Gryffindor", 2, 5, "Prefect", "Student"]),
    );
}

#[test]
fn should_execute_a_query_with_a_case_when_ref_then_else_end_operator() {
    let text = r#"select case when "first_name" = "last_name" then $1 else $2 end as "title" from "wizard""#;
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [eb.case()
                        .when_ref("first_name", "=", "last_name")
                        .then("match")
                        .else_("no")
                        .end()
                        .as_("title")]
                })
                .compile()
        },
        expected(text, params!["match", "no"]),
        expected(text.replace("$1", "?").replace("$2", "?"), params!["match", "no"]),
    );
}

#[test]
fn should_execute_a_query_with_a_case_when_ref_then_else_ref_end_operator() {
    let text = r#"select case when "first_name" = "last_name" then $1 else "last_name" end as "title" from "wizard""#;
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [eb.case()
                        .when_ref("first_name", "=", "last_name")
                        .then("match")
                        .else_ref("last_name")
                        .end()
                        .as_("title")]
                })
                .compile()
        },
        expected(text, params!["match"]),
        expected(text.replace("$1", "?"), params!["match"]),
    );
}

#[test]
fn then_and_else_write_numbers_booleans_and_null_into_the_sql_and_bind_the_rest() {
    let text = lines(&[
        r#"select case when "year" > @1 then 1 when "year" > @2 then 2.5 when "year" > @3 then true"#,
        r#"when "year" > @4 then null else @5 end as "grade" from "wizard""#,
    ]);
    let (postgres, sqlite) = dialects(&text);
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [eb.case()
                        .when("year", ">", 6)
                        .then(1)
                        .when("year", ">", 5)
                        .then(2.5)
                        .when("year", ">", 4)
                        .then(true)
                        .when("year", ">", 3)
                        .then(None::<i32>)
                        .else_("below")
                        .end()
                        .as_("grade")]
                })
                .compile()
        },
        expected(&postgres, params![6, 5, 4, 3, "below"]),
        expected(&sqlite, params![6, 5, 4, 3, "below"]),
    );
    // `then_expr` binds a number as a parameter, as `eb.val` does.
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| [eb.case().when("year", ">", 5).then_expr(1).end().as_("grade")])
                .compile()
        },
        expected(
            r#"select case when "year" > $1 then $2 end as "grade" from "wizard""#,
            params![5, 1],
        ),
        expected(
            r#"select case when "year" > ? then ? end as "grade" from "wizard""#,
            params![5, 1],
        ),
    );
}

#[test]
fn end_case_writes_the_statement_form() {
    let text = r#"select case when "year" > 5 then 1 end case as "grade" from "wizard""#;
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [eb.case()
                        .when("year", ">", sql::raw("5"))
                        .then(1)
                        .end_case()
                        .as_("grade")]
                })
                .compile()
        },
        expected(text, params![]),
        expected(text, params![]),
    );
}

#[test]
fn a_case_error_is_returned_by_compile() {
    test_error(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| [eb.case().when("year", "lke", 5).then(1).end().as_("grade")])
                .compile()
        },
        |error| matches!(error, Error::InvalidOperator { .. }),
    );
    test_error(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| [eb.case_value("a.b.c.d").when(1).then(1).end().as_("grade")])
                .compile()
        },
        |error| matches!(error, Error::InvalidReference { .. }),
    );
    test_error(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| [eb.case().when("year", ">", 5).then_ref("a..b").end().as_("grade")])
                .compile()
        },
        |error| matches!(error, Error::InvalidReference { .. }),
    );
}
