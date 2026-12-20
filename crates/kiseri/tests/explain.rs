//! Kysely's `explain.test.ts` (`ported 6 / skipped 0 of 6`) and its `modifyEnd` cases in the
//! select, insert, update, and delete tests: `explain` before each statement kind, with a format and options, and `modify_end`.
//!
//! Kysely's Postgres and MySQL expectations carry over. SQLite writes the options bare and has no
//! `format`, so its tests are Kiseri's own.
//!
//! Kysely's `explain` runs the statement and returns its rows; here `explain` returns the builder,
//! so these tests compile it. The conformance suite runs it.

#[macro_use]
mod common;

use kiseri::query_compiler::Clause;
use kiseri::{ExplainFormat, sql};

use common::{expected, refused, test_sql, test_sql_mysql, test_sql_postgres, test_sql_sqlite, test_sql_sqlite_error};

#[test]
fn should_add_explain_statement_before_selects() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_all()
                .limit(5)
                .explain(None, None)
                .compile()
        },
        expected(r#"explain select * from "wizard" limit $1"#, params![5]),
        expected(r#"explain select * from "wizard" limit ?"#, params![5]),
    );
}

#[test]
fn should_add_explain_statement_before_inserts() {
    test_sql(
        |db| {
            db.insert_into("wizard")
                .values([("first_name", "Harry".into())])
                .explain(None, None)
                .compile()
        },
        expected(r#"explain insert into "wizard" ("first_name") values ($1)"#, params!["Harry"]),
        expected(r#"explain insert into "wizard" ("first_name") values (?)"#, params!["Harry"]),
    );
}

#[test]
fn should_add_explain_statement_before_updates() {
    test_sql(
        |db| {
            db.update_table("wizard")
                .set("first_name", "Neville")
                .and_where("id", "=", 123)
                .explain(None, None)
                .compile()
        },
        expected(
            r#"explain update "wizard" set "first_name" = $1 where "id" = $2"#,
            params!["Neville", 123],
        ),
        expected(
            r#"explain update "wizard" set "first_name" = ? where "id" = ?"#,
            params!["Neville", 123],
        ),
    );
}

#[test]
fn should_add_explain_statement_before_deletes() {
    test_sql(
        |db| {
            db.delete_from("wizard")
                .and_where("id", "=", 123)
                .explain(None, None)
                .compile()
        },
        expected(r#"explain delete from "wizard" where "id" = $1"#, params![123]),
        expected(r#"explain delete from "wizard" where "id" = ?"#, params![123]),
    );
}

#[test]
fn should_add_explain_statement_before_replaces() {
    let build = |db: &kiseri::Kiseri| {
        db.replace_into("wizard")
            .values([("id", 123.into()), ("first_name", "Harry".into())])
            .explain(None, None)
            .compile()
    };
    test_sql_mysql(
        build,
        expected(
            "explain replace into `wizard` (`id`, `first_name`) values (?, ?)",
            params![123, "Harry"],
        ),
    );
    test_sql_sqlite(
        build,
        expected(
            r#"explain replace into "wizard" ("id", "first_name") values (?, ?)"#,
            params![123, "Harry"],
        ),
    );
}

#[test]
fn should_add_explain_statement_before_select_with_analyze_in_postgres() {
    test_sql_postgres(
        |db| {
            db.select_from("wizard")
                .and_where("id", "=", 123)
                .select_all()
                .explain(Some(ExplainFormat::Json), Some(sql::raw("analyze")))
                .compile()
        },
        expected(
            r#"explain (analyze, format json) select * from "wizard" where "id" = $1"#,
            params![123],
        ),
    );
}

#[test]
fn should_add_explain_statement_before_select_with_analyze_in_mysql() {
    test_sql_mysql(
        |db| {
            db.select_from("wizard")
                .and_where("id", "=", 123)
                .select_all()
                .explain(Some(ExplainFormat::Tree), Some(sql::raw("analyze")))
                .compile()
        },
        expected(
            "explain analyze format=tree select * from `wizard` where `id` = ?",
            params![123],
        ),
    );
}

#[test]
fn a_format_alone_and_options_alone_are_written_without_the_other() {
    let format = |db: &kiseri::Kiseri| {
        db.select_from("wizard")
            .select("id")
            .explain(Some(ExplainFormat::Json), None)
            .compile()
    };
    test_sql_postgres(
        format,
        expected(r#"explain (format json) select "id" from "wizard""#, params![]),
    );
    test_sql_mysql(format, expected("explain format=json select `id` from `wizard`", params![]));
    let options = |db: &kiseri::Kiseri| {
        db.select_from("wizard")
            .select("id")
            .explain(None, Some(sql::raw("analyze")))
            .compile()
    };
    test_sql_postgres(options, expected(r#"explain (analyze) select "id" from "wizard""#, params![]));
    test_sql_mysql(options, expected("explain analyze select `id` from `wizard`", params![]));
}

#[test]
fn sqlite_takes_options_bare_and_refuses_a_format() {
    test_sql_sqlite(
        |db| {
            db.select_from("wizard")
                .select("id")
                .explain(None, Some(sql::raw("query plan")))
                .compile()
        },
        expected(r#"explain query plan select "id" from "wizard""#, params![]),
    );
    test_sql_sqlite_error(
        |db| {
            db.select_from("wizard")
                .select("id")
                .explain(Some(ExplainFormat::Json), None)
                .compile()
        },
        refused(Clause::ExplainFormat),
    );
}

#[test]
fn a_later_explain_replaces_the_earlier_one() {
    test_sql_mysql(
        |db| {
            db.select_from("wizard")
                .select("id")
                .explain(Some(ExplainFormat::Json), None)
                .explain(None, None)
                .compile()
        },
        expected("explain select `id` from `wizard`", params![]),
    );
}

#[test]
fn a_subquery_is_not_explained() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [eb.select_from("house")
                        .select("name")
                        .explain(None, None)
                        .as_("house_name")]
                })
                .compile()
        },
        expected(
            r#"select (select "name" from "house") as "house_name" from "wizard""#,
            params![],
        ),
        expected(
            r#"select (select "name" from "house") as "house_name" from "wizard""#,
            params![],
        ),
    );
}

#[test]
fn an_explain_option_that_fails_to_build_is_returned_by_compile() {
    let error = kiseri::Kiseri::new(kiseri_sqlite::SqliteDialect::compile_only())
        .select_from("wizard")
        .select("id")
        .explain(None, Some(sql::table("a.")))
        .compile()
        .unwrap_err();
    assert!(matches!(error, kiseri::Error::InvalidReference { .. }), "{error:?}");
}

#[test]
fn modify_end_adds_arbitrary_sql_to_the_end_of_a_select() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select("last_name")
                .and_where("first_name", "=", "Harry")
                .modify_end(sql::raw("for update"))
                .compile()
        },
        expected(
            r#"select "last_name" from "wizard" where "first_name" = $1 for update"#,
            params!["Harry"],
        ),
        expected(
            r#"select "last_name" from "wizard" where "first_name" = ? for update"#,
            params!["Harry"],
        ),
    );
}

#[test]
fn modify_end_follows_the_row_lock_keywords_and_keeps_its_order() {
    test_sql_postgres(
        |db| {
            db.select_from("wizard")
                .select("id")
                .modify_end(sql::raw("-- first"))
                .for_update()
                .modify_end(sql::raw("-- second"))
                .compile()
        },
        expected(r#"select "id" from "wizard" for update -- first -- second"#, params![]),
    );
}

#[test]
fn modify_end_adds_arbitrary_sql_to_the_end_of_an_insert() {
    test_sql(
        |db| {
            db.insert_into("wizard")
                .values([("first_name", "Harry".into())])
                .modify_end(sql::raw("-- this is a comment"))
                .compile()
        },
        expected(
            r#"insert into "wizard" ("first_name") values ($1) -- this is a comment"#,
            params!["Harry"],
        ),
        expected(
            r#"insert into "wizard" ("first_name") values (?) -- this is a comment"#,
            params!["Harry"],
        ),
    );
}

#[test]
fn modify_end_adds_arbitrary_sql_to_the_end_of_an_update() {
    test_sql(
        |db| {
            db.update_table("wizard")
                .set("first_name", "Neville")
                .and_where("first_name", "=", "Harry")
                .modify_end(sql::raw("-- this is a comment"))
                .compile()
        },
        expected(
            r#"update "wizard" set "first_name" = $1 where "first_name" = $2 -- this is a comment"#,
            params!["Neville", "Harry"],
        ),
        expected(
            r#"update "wizard" set "first_name" = ? where "first_name" = ? -- this is a comment"#,
            params!["Neville", "Harry"],
        ),
    );
}

#[test]
fn modify_end_adds_arbitrary_sql_to_the_end_of_a_delete() {
    test_sql(
        |db| {
            db.delete_from("wizard")
                .and_where("first_name", "=", "Harry")
                .modify_end(sql::raw("-- this is a comment"))
                .compile()
        },
        expected(
            r#"delete from "wizard" where "first_name" = $1 -- this is a comment"#,
            params!["Harry"],
        ),
        expected(
            r#"delete from "wizard" where "first_name" = ? -- this is a comment"#,
            params!["Harry"],
        ),
    );
}

#[test]
fn modify_end_sits_inside_the_parentheses_of_a_subquery() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [eb.select_from("house")
                        .select("name")
                        .modify_end(sql::raw("limit 1"))
                        .as_("house_name")]
                })
                .compile()
        },
        expected(
            r#"select (select "name" from "house" limit 1) as "house_name" from "wizard""#,
            params![],
        ),
        expected(
            r#"select (select "name" from "house" limit 1) as "house_name" from "wizard""#,
            params![],
        ),
    );
}

#[test]
fn explain_and_modify_end_pass_through_the_plugins() {
    use kiseri::plugin::WithSchema;
    let db = kiseri::Kiseri::new(kiseri_sqlite::SqliteDialect::compile_only()).with_plugin(WithSchema::new("hogwarts"));
    let query = db
        .update_table("wizard")
        .set("year", 7)
        .explain(None, None)
        .modify_end(sql::raw("-- note"))
        .compile()
        .unwrap();
    assert_eq!(query.sql, r#"explain update "hogwarts"."wizard" set "year" = ? -- note"#);
}
