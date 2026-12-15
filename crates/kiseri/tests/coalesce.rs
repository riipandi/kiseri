//! Kysely's `coalesce.test.ts`, for SQLite and Postgres: `ported 3 / skipped 0 of 3`.
//!
//! Each test keeps the cases that need no dynamic reference (`db.dynamic.ref`), which this crate
//! does not have; the `sql` template with a bound number is `eb.val(..)`, and
//! `sql.lit('(N/A)')`, which writes a text literal, is `sql::raw("'(N/A)'")` because `sql::lit`
//! takes numbers, booleans, and null only. Kysely runs the single-item test on Postgres and
//! MySQL only (SQLite wants two arguments).

#[macro_use]
mod common;

use common::{expected, lines, test_sql, test_sql_postgres};
use kiseri::sql;

#[test]
fn should_coalesce_a_single_item() {
    test_sql_postgres(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [
                        eb.fn_().coalesce(["first_name"]).as_("ColumnReference"),
                        eb.fn_().coalesce([eb.val(1)]).as_("Value"),
                        eb.fn_().coalesce([eb.fn_().max("first_name")]).as_("AggregateFunction"),
                    ]
                })
                .group_by(["first_name"])
                .compile()
        },
        expected(
            lines(&[
                r#"select coalesce("first_name") as "ColumnReference", coalesce($1) as "Value","#,
                r#"coalesce(max("first_name")) as "AggregateFunction" from "wizard" group by "first_name""#,
            ]),
            params![1],
        ),
    );
}

#[test]
fn should_coalesce_two_items() {
    let text = |placeholders: [&str; 3]| {
        lines(&[
            r#"select coalesce("first_name", "last_name") as "ColumnReference0","#,
            &format!(r#"coalesce("first_name", {}) as "ColumnReference2","#, placeholders[0]),
            r#"coalesce("first_name", max("last_name")) as "ColumnReference3","#,
            &format!(r#"coalesce({}, {}) as "ValueReference0","#, placeholders[1], placeholders[2]),
            r#"coalesce(max("first_name"), max("last_name")) as "AggregateFunction0","#,
            r#"coalesce(max("first_name"), "last_name") as "AggregateFunction1""#,
            r#"from "wizard" group by "first_name", "last_name""#,
        ])
    };
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [
                        eb.fn_().coalesce(("first_name", "last_name")).as_("ColumnReference0"),
                        eb.fn_().coalesce(("first_name", eb.val(1))).as_("ColumnReference2"),
                        eb.fn_()
                            .coalesce(("first_name", eb.fn_().max("last_name")))
                            .as_("ColumnReference3"),
                        eb.fn_().coalesce((eb.val(3), eb.val(4))).as_("ValueReference0"),
                        eb.fn_()
                            .coalesce((eb.fn_().max("first_name"), eb.fn_().max("last_name")))
                            .as_("AggregateFunction0"),
                        eb.fn_()
                            .coalesce((eb.fn_().max("first_name"), "last_name"))
                            .as_("AggregateFunction1"),
                    ]
                })
                .group_by(["first_name", "last_name"])
                .compile()
        },
        expected(text(["$1", "$2", "$3"]), params![1, 3, 4]),
        expected(text(["?", "?", "?"]), params![1, 3, 4]),
    );
}

#[test]
fn should_coalesce_four_items() {
    let text = lines(&[
        r#"select coalesce("first_name", "last_name", max("last_name"), '(N/A)') as "name""#,
        r#"from "wizard" group by "first_name", "last_name""#,
    ]);
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [eb.fn_()
                        .coalesce(("first_name", "last_name", eb.fn_().max("last_name"), sql::raw("'(N/A)'")))
                        .as_("name")]
                })
                .group_by(["first_name", "last_name"])
                .compile()
        },
        expected(&text, params![]),
        expected(&text, params![]),
    );
}
