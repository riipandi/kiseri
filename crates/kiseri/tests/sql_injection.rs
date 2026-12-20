//! Kysely's `sql-injection.test.ts`, for SQLite and Postgres: `ported 1 / skipped 6 of 7`.
//!
//! Kysely's `sql.lit` writes a string into the SQL with its quotes doubled. `sql::lit` here
//! takes numbers, booleans, and `null` only, because the escaping of a string literal depends on
//! the server (`standard_conforming_strings` on Postgres), so the string case compiles to an
//! error and the value goes in as a bound parameter instead.
//!
//! The three cases of the file that compare SQL text without `testSql` (hostile table names,
//! column references, and literals) follow the ported case, and so does one more for function
//! names, which Kysely writes as they are; they are not part of the count.
//!
//! Skipped, with the feature each waits for:
//!
//! - CTEs and the JSON path helpers (`ref(column, '->$').key(...)`): "should not allow SQL
//!   injection in $.key JSON paths", "should not allow SQL injection via backslash escape in
//!   $.key JSON paths", "should not allow exfiltration via dots in $.key JSON paths", "should not
//!   allow exfiltration via dots and working around quotes in $.key JSON paths", "should not allow
//!   exfiltration via brackets in $.key JSON paths", "should not allow exfiltration via wildcard
//!   in $.key JSON paths"

#[macro_use]
mod common;

use kiseri::{Error, sql};

use common::{expected, test_error, test_sql, test_sql_mysql, test_sql_without_mysql};

#[test]
fn should_not_allow_sql_injection_via_backslash_escape_in_string_literals() {
    let injection = r#"\'; drop table "wizard"; -- "#;
    // Kysely writes the escaped literal; a string cannot be written into the SQL here.
    test_error(
        |db| {
            db.select_from("wizard")
                .and_where("first_name", "=", sql::lit(injection))
                .select_all()
                .compile()
        },
        |e| {
            matches!(e, Error::InvalidImmediateValue { value }
                if *value == format!("{:?}", kiseri::Value::from(injection)))
        },
    );
    test_sql(
        |db| {
            db.select_from("wizard")
                .and_where("first_name", "=", injection)
                .select_all()
                .compile()
        },
        expected(r#"select * from "wizard" where "first_name" = $1"#, params![injection]),
        expected(r#"select * from "wizard" where "first_name" = ?"#, params![injection]),
    );
}

#[test]
fn should_not_allow_sql_injection_in_table_names() {
    let build = |db: &kiseri::Kiseri| {
        db.select_from(r#"wizard"; drop table wizard --"#)
            .select_all()
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(r#"select * from "wizard""; drop table wizard --""#, params![]),
        expected(r#"select * from "wizard""; drop table wizard --""#, params![]),
    );
    test_sql_mysql(build, expected(r#"select * from `wizard"; drop table wizard --`"#, params![]));
}

#[test]
fn should_not_allow_sql_injection_in_column_refs() {
    let build = |db: &kiseri::Kiseri| {
        db.select_from("wizard")
            .select_all()
            .and_where(sql::ref_(r#"first_name"; drop table wizard --"#), "=", 1)
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            r#"select * from "wizard" where "first_name""; drop table wizard --" = $1"#,
            params![1],
        ),
        expected(
            r#"select * from "wizard" where "first_name""; drop table wizard --" = ?"#,
            params![1],
        ),
    );
    test_sql_mysql(
        build,
        expected(
            r#"select * from `wizard` where `first_name"; drop table wizard --` = ?"#,
            params![1],
        ),
    );
}

#[test]
fn should_not_allow_sql_injection_in_literals() {
    let injection = "Albus'; drop table wizard --";
    test_error(
        |db| {
            db.select_from("wizard")
                .and_where("first_name", "=", sql::lit(injection))
                .select_all()
                .compile()
        },
        |e| {
            matches!(e, Error::InvalidImmediateValue { value }
                if *value == format!("{:?}", kiseri::Value::from(injection)))
        },
    );
}

#[test]
fn should_not_allow_sql_injection_in_function_names() {
    let injection = r#"count(*) from "wizard"; drop table "wizard"; --"#;
    test_error(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| [eb.fn_().call(injection, ["first_name"]).as_("n")])
                .compile()
        },
        |e| matches!(e, Error::InvalidFunctionName { name } if name == injection),
    );
    test_error(
        |db| {
            db.select_from("wizard")
                .select("first_name")
                .order_by((db.fn_().agg(injection, ()), "desc"))
                .compile()
        },
        |e| matches!(e, Error::InvalidFunctionName { name } if name == injection),
    );
}
