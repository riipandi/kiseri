//! Kysely's `set-operation.test.ts`, for SQLite and Postgres: `ported 11 / skipped 0 of 11`.
//!
//! Kysely's array and callback forms are the arrays and closures of `IntoSetOperands`. Kysely's
//! `person` is `wizard`, `pet` is `spell`, and `toy` is `artifact`. `intersect all`, `except all`,
//! and a parenthesized operand run on Postgres only, so SQLite returns `Error::UnsupportedClause`
//! for them.

#[macro_use]
mod common;

use common::{expected, lines, test_error, test_sql, test_sql_postgres, test_sql_sqlite_error};
use kiseri::{Error, ExpressionBuilder};

fn unsupported(error: &Error) -> bool {
    matches!(error, Error::UnsupportedClause { dialect: "SQLite", .. })
}

#[test]
fn should_combine_two_select_queries_using_union() {
    let sql = lines(&[
        r#"select "id", "first_name" as "name" from "wizard" union"#,
        r#"select "id", "name" from "spell" order by "name""#,
    ]);
    test_sql(
        |db| {
            db.select_from("wizard")
                .select(["id", "first_name as name"])
                .union(db.select_from("spell").select(["id", "name"]))
                .order_by("name")
                .compile()
        },
        expected(&sql, params![]),
        expected(&sql, params![]),
    );
}

#[test]
fn should_combine_multiple_select_queries_using_union_with_an_array() {
    let sql = lines(&[
        r#"select "id", "first_name" as "name" from "wizard" union select "id", "name" from "spell""#,
        r#"union select "id", "incantation" as "name" from "spell" order by "name""#,
    ]);
    test_sql(
        |db| {
            db.select_from("wizard")
                .select(["id", "first_name as name"])
                .union([
                    db.select_from("spell").select(["id", "name"]),
                    db.select_from("spell").select(["id", "incantation as name"]),
                ])
                .order_by("name")
                .compile()
        },
        expected(&sql, params![]),
        expected(&sql, params![]),
    );
}

#[test]
fn should_combine_multiple_select_queries_using_union_with_a_callback_returning_an_array() {
    let sql = lines(&[
        r#"select "id", "first_name" as "name" from "wizard" union select "id", "name" from "spell""#,
        r#"union select "id", "incantation" as "name" from "spell" order by "name""#,
    ]);
    test_sql(
        |db| {
            db.select_from("wizard")
                .select(["id", "first_name as name"])
                .union(|eb: &ExpressionBuilder| {
                    [
                        eb.select_from("spell").select(["id", "name"]),
                        eb.select_from("spell").select(["id", "incantation as name"]),
                    ]
                })
                .order_by("name")
                .compile()
        },
        expected(&sql, params![]),
        expected(&sql, params![]),
    );
}

#[test]
fn should_combine_three_select_queries_using_union_and_an_expression_builder() {
    let sql = lines(&[
        r#"select "id", "first_name" as "name" from "wizard" union"#,
        r#"(select "id", "name" from "spell" union select "id", "name" from "artifact") order by "name""#,
    ]);
    let build = |db: &kiseri::Kiseri| {
        db.select_from("wizard")
            .select(["id", "first_name as name"])
            .union(|eb: &ExpressionBuilder| {
                eb.parens(
                    eb.select_from("spell")
                        .select(["id", "name"])
                        .union(eb.select_from("artifact").select(["id", "name"])),
                )
            })
            .order_by("name")
            .compile()
    };
    test_sql_postgres(build, expected(&sql, params![]));
    test_sql_sqlite_error(build, unsupported);
}

#[test]
fn should_combine_two_select_queries_using_union_all() {
    let sql = lines(&[
        r#"select "id", "first_name" as "name" from "wizard" union all"#,
        r#"select "id", "name" from "spell" order by "name""#,
    ]);
    test_sql(
        |db| {
            db.select_from("wizard")
                .select(["id", "first_name as name"])
                .union_all(db.select_from("spell").select(["id", "name"]))
                .order_by("name")
                .compile()
        },
        expected(&sql, params![]),
        expected(&sql, params![]),
    );
}

#[test]
fn should_combine_three_select_queries_using_union_and_union_all() {
    let sql = lines(&[
        r#"select "id", "first_name" as "name" from "wizard" union select "id", "name" from "spell""#,
        r#"union all select "id", "name" from "artifact" order by "name""#,
    ]);
    test_sql(
        |db| {
            db.select_from("wizard")
                .select(["id", "first_name as name"])
                .union(db.select_from("spell").select(["id", "name"]))
                .union_all(db.select_from("artifact").select(["id", "name"]))
                .order_by("name")
                .compile()
        },
        expected(&sql, params![]),
        expected(&sql, params![]),
    );
}

#[test]
fn should_combine_two_select_queries_using_intersect() {
    let sql = lines(&[
        r#"select "id", "first_name" as "name" from "wizard" intersect"#,
        r#"select "id", "name" from "spell" order by "name""#,
    ]);
    test_sql(
        |db| {
            db.select_from("wizard")
                .select(["id", "first_name as name"])
                .intersect(db.select_from("spell").select(["id", "name"]))
                .order_by("name")
                .compile()
        },
        expected(&sql, params![]),
        expected(&sql, params![]),
    );
}

#[test]
fn should_combine_two_select_queries_using_except() {
    let sql = lines(&[
        r#"select "id", "first_name" as "name" from "wizard" except"#,
        r#"select "id", "name" from "spell" order by "name""#,
    ]);
    test_sql(
        |db| {
            db.select_from("wizard")
                .select(["id", "first_name as name"])
                .except(db.select_from("spell").select(["id", "name"]))
                .order_by("name")
                .compile()
        },
        expected(&sql, params![]),
        expected(&sql, params![]),
    );
}

#[test]
fn should_combine_three_queries_using_union_union_all_intersect_and_except() {
    let sql = lines(&[
        r#"select "id", "first_name" as "name" from "wizard" union select "id", "name" from "spell""#,
        r#"union all select "id", "name" from "artifact" intersect select "id", "name" from "spell""#,
        r#"except select "id", "name" from "artifact" order by "name""#,
    ]);
    test_sql(
        |db| {
            db.select_from("wizard")
                .select(["id", "first_name as name"])
                .union(db.select_from("spell").select(["id", "name"]))
                .union_all(db.select_from("artifact").select(["id", "name"]))
                .intersect(db.select_from("spell").select(["id", "name"]))
                .except(db.select_from("artifact").select(["id", "name"]))
                .order_by("name")
                .compile()
        },
        expected(&sql, params![]),
        expected(&sql, params![]),
    );
}

#[test]
fn should_combine_two_select_queries_using_intersect_all() {
    let sql = lines(&[
        r#"select "id", "first_name" as "name" from "wizard" intersect all"#,
        r#"select "id", "name" from "spell" order by "name""#,
    ]);
    let build = |db: &kiseri::Kiseri| {
        db.select_from("wizard")
            .select(["id", "first_name as name"])
            .intersect_all(db.select_from("spell").select(["id", "name"]))
            .order_by("name")
            .compile()
    };
    test_sql_postgres(build, expected(&sql, params![]));
    test_sql_sqlite_error(build, unsupported);
}

#[test]
fn should_combine_two_select_queries_using_except_all() {
    let sql = lines(&[
        r#"select "id", "first_name" as "name" from "wizard" except all"#,
        r#"select "id", "name" from "spell" order by "name""#,
    ]);
    let build = |db: &kiseri::Kiseri| {
        db.select_from("wizard")
            .select(["id", "first_name as name"])
            .except_all(db.select_from("spell").select(["id", "name"]))
            .order_by("name")
            .compile()
    };
    test_sql_postgres(build, expected(&sql, params![]));
    test_sql_sqlite_error(build, unsupported);
}

#[test]
fn a_set_operation_keeps_the_parameters_of_every_query_in_order() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select("first_name as name")
                .and_where("house_id", "=", 1)
                .union(db.select_from("spell").select("name").and_where("level", ">", 3))
                .limit(5)
                .compile()
        },
        expected(
            r#"select "first_name" as "name" from "wizard" where "house_id" = $1 union select "name" from "spell" where "level" > $2 limit $3"#,
            params![1, 3, 5],
        ),
        expected(
            r#"select "first_name" as "name" from "wizard" where "house_id" = ? union select "name" from "spell" where "level" > ? limit ?"#,
            params![1, 3, 5],
        ),
    );
}

#[test]
fn a_set_operand_that_fails_to_build_fails_compile() {
    test_error(
        |db| {
            db.select_from("wizard")
                .select("id")
                .union(db.select_from("a.b.c").select("id"))
                .compile()
        },
        |error| matches!(error, Error::InvalidReference { reference } if reference == "a.b.c"),
    );
}
