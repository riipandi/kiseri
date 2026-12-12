//! Kysely's `order-by.test.ts`, for SQLite and Postgres: `ported 5 / skipped 6 of 11`.
//!
//! Two forms Kysely accepts are replaced by a direction argument, so the call differs and the
//! SQL is the same: the array of sort keys (`orderBy(['a', 'b desc'])`) is one `order_by` call
//! per key, and the `"col desc"` string form (deprecated in Kysely) is `("col", "desc")`.
//!
//! Skipped, with the feature each waits for:
//!
//! - sort keys that are raw SQL or function calls (`sql`, `fn.coalesce`): "should order by
//!   expressions", "order by raw expression and a direction"
//! - null ordering: "order by nulls first", "order by nulls last"
//! - `collate`: "order by collate"
//! - a raw SQL direction: "order by raw expression in direction"

#[macro_use]
mod common;

use kiseri::OrderByDirection;

use common::{expected, lines, test_sql};

#[test]
fn should_order_by_one_column() {
    test_sql(
        |db| db.select_from("wizard").select_all().order_by("first_name").compile(),
        expected(r#"select * from "wizard" order by "first_name""#, params![]),
        expected(r#"select * from "wizard" order by "first_name""#, params![]),
    );
}

#[test]
fn should_order_by_two_columns_in_two_invocations() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_all()
                .order_by("first_name")
                .order_by(("last_name", "desc"))
                .compile()
        },
        expected(r#"select * from "wizard" order by "first_name", "last_name" desc"#, params![]),
        expected(r#"select * from "wizard" order by "first_name", "last_name" desc"#, params![]),
    );
}

#[test]
fn should_order_by_two_columns_in_one_invocations() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_all()
                .order_by("first_name")
                .order_by(("last_name", "desc"))
                .compile()
        },
        expected(r#"select * from "wizard" order by "first_name", "last_name" desc"#, params![]),
        expected(r#"select * from "wizard" order by "first_name", "last_name" desc"#, params![]),
    );
}

#[test]
fn should_order_by_aliased_columns() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select([
                    "first_name as fn",
                    "middle_name as mn",
                    "last_name as ln",
                    "house_id as h",
                ])
                .order_by("fn")
                .order_by(("mn", "asc"))
                .order_by(("ln", "desc"))
                .order_by("h")
                .compile()
        },
        expected(
            lines(&[
                r#"select "first_name" as "fn","#,
                r#""middle_name" as "mn","#,
                r#""last_name" as "ln","#,
                r#""house_id" as "h""#,
                r#"from "wizard" order by "fn", "mn" asc, "ln" desc, "h""#,
            ]),
            params![],
        ),
        expected(
            lines(&[
                r#"select "first_name" as "fn","#,
                r#""middle_name" as "mn","#,
                r#""last_name" as "ln","#,
                r#""house_id" as "h""#,
                r#"from "wizard" order by "fn", "mn" asc, "ln" desc, "h""#,
            ]),
            params![],
        ),
    );
}

#[test]
fn order_by_a_direction_via_builder() {
    // Kysely's `(ob) => ob.desc()` is the `OrderByDirection` enum here.
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_all()
                .order_by(("last_name", OrderByDirection::Desc))
                .order_by(("first_name", OrderByDirection::Asc))
                .compile()
        },
        expected(
            r#"select * from "wizard" order by "last_name" desc, "first_name" asc"#,
            params![],
        ),
        expected(
            r#"select * from "wizard" order by "last_name" desc, "first_name" asc"#,
            params![],
        ),
    );
}
