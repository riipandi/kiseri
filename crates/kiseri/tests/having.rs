//! Kysely's `having.test.ts`, for SQLite and Postgres: `ported 1 / skipped 2 of 3`.
//!
//! Skipped, with the feature each waits for:
//!
//! - aliased expressions in `select` and functions (`fn.count`) as the left side of a
//!   comparison: "should add a having statement", "should use an aggregate function in a having
//!   statement"

#[macro_use]
mod common;

use common::{expected, test_sql};

#[test]
fn smoke_test_for_all_having_methods() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_all()
                .group_by("first_name")
                .having_expr(|eb| {
                    eb.or([
                        eb.cmp("id", "in", [1, 2, 3]),
                        eb.cmp("first_name", "<", "Hagrid"),
                        eb.cmp("first_name", "=", eb.ref_("first_name")),
                    ])
                })
                .having_ref("first_name", "=", "first_name")
                .having_expr(|eb| eb.not(eb.exists(eb.select_from("spell").select("id"))))
                .compile()
        },
        expected(
            concat!(
                r#"select * from "wizard" group by "first_name" having ("id" in ($1, $2, $3) or "first_name" < $4 "#,
                r#"or "first_name" = "first_name") and "first_name" = "first_name" "#,
                r#"and not exists (select "id" from "spell")"#,
            ),
            params![1, 2, 3, "Hagrid"],
        ),
        expected(
            concat!(
                r#"select * from "wizard" group by "first_name" having ("id" in (?, ?, ?) or "first_name" < ? "#,
                r#"or "first_name" = "first_name") and "first_name" = "first_name" "#,
                r#"and not exists (select "id" from "spell")"#,
            ),
            params![1, 2, 3, "Hagrid"],
        ),
    );
}
