//! Kysely's `join.test.ts`, for SQLite and Postgres: `ported 9 / skipped 10 of 19`.
//!
//! Skipped, with the feature each waits for:
//!
//! - the join callback (`on`, `on_ref`, `on_expr`, `on_true`): "should inner join a table using a
//!   complex `on` expression", "should inner join a table using multiple "on" statements",
//!   "should inner join a table using "exists" statements", "should left join a table using
//!   multiple "on" statements", "should left join a table using "not exists" statements"
//! - lateral joins: "should join an expression laterally", "should left join an expression
//!   laterally", "should cross join an expression laterally"
//! - `cross apply` and `outer apply`, which only MSSQL has (no SQLite or Postgres expectation):
//!   "should cross apply an expression", "should outer apply an expression"

#[macro_use]
mod common;

use common::{expected, test_sql};

#[test]
fn should_inner_join_a_table() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .inner_join("spell", "spell.wizard_id", "wizard.id")
                .select_all()
                .order_by("wizard.first_name")
                .compile()
        },
        expected(
            r#"select * from "wizard" inner join "spell" on "spell"."wizard_id" = "wizard"."id" order by "wizard"."first_name""#,
            params![],
        ),
        expected(
            r#"select * from "wizard" inner join "spell" on "spell"."wizard_id" = "wizard"."id" order by "wizard"."first_name""#,
            params![],
        ),
    );
}

#[test]
fn should_inner_join_multiple_tables() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .inner_join("spell", "spell.wizard_id", "wizard.id")
                .inner_join("artifact", "artifact.spell_id", "spell.id")
                .select(["spell.name as spell_name", "artifact.name as artifact_name"])
                .and_where("first_name", "=", "Hermione")
                .compile()
        },
        expected(
            concat!(
                r#"select "spell"."name" as "spell_name", "artifact"."name" as "artifact_name" "#,
                r#"from "wizard" inner join "spell" on "spell"."wizard_id" = "wizard"."id" "#,
                r#"inner join "artifact" on "artifact"."spell_id" = "spell"."id" where "first_name" = $1"#,
            ),
            params!["Hermione"],
        ),
        expected(
            concat!(
                r#"select "spell"."name" as "spell_name", "artifact"."name" as "artifact_name" "#,
                r#"from "wizard" inner join "spell" on "spell"."wizard_id" = "wizard"."id" "#,
                r#"inner join "artifact" on "artifact"."spell_id" = "spell"."id" where "first_name" = ?"#,
            ),
            params!["Hermione"],
        ),
    );
}

#[test]
fn should_left_join_a_table() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .left_join("spell", "spell.wizard_id", "wizard.id")
                .select_all()
                .order_by("wizard.first_name")
                .compile()
        },
        expected(
            r#"select * from "wizard" left join "spell" on "spell"."wizard_id" = "wizard"."id" order by "wizard"."first_name""#,
            params![],
        ),
        expected(
            r#"select * from "wizard" left join "spell" on "spell"."wizard_id" = "wizard"."id" order by "wizard"."first_name""#,
            params![],
        ),
    );
}

#[test]
fn should_left_join_multiple_tables() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .left_join("spell", "spell.wizard_id", "wizard.id")
                .left_join("artifact", "artifact.spell_id", "spell.id")
                .select(["spell.name as spell_name", "artifact.name as artifact_name"])
                .and_where("first_name", "=", "Hermione")
                .compile()
        },
        expected(
            concat!(
                r#"select "spell"."name" as "spell_name", "artifact"."name" as "artifact_name" "#,
                r#"from "wizard" left join "spell" on "spell"."wizard_id" = "wizard"."id" "#,
                r#"left join "artifact" on "artifact"."spell_id" = "spell"."id" where "first_name" = $1"#,
            ),
            params!["Hermione"],
        ),
        expected(
            concat!(
                r#"select "spell"."name" as "spell_name", "artifact"."name" as "artifact_name" "#,
                r#"from "wizard" left join "spell" on "spell"."wizard_id" = "wizard"."id" "#,
                r#"left join "artifact" on "artifact"."spell_id" = "spell"."id" where "first_name" = ?"#,
            ),
            params!["Hermione"],
        ),
    );
}

#[test]
fn should_right_join_a_table() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .right_join("spell", "spell.wizard_id", "wizard.id")
                .select_all()
                .order_by("wizard.first_name")
                .compile()
        },
        expected(
            r#"select * from "wizard" right join "spell" on "spell"."wizard_id" = "wizard"."id" order by "wizard"."first_name""#,
            params![],
        ),
        expected(
            r#"select * from "wizard" right join "spell" on "spell"."wizard_id" = "wizard"."id" order by "wizard"."first_name""#,
            params![],
        ),
    );
}

#[test]
fn should_full_join_a_table() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .full_join("spell", "spell.wizard_id", "wizard.id")
                .select_all()
                .order_by("wizard.first_name")
                .compile()
        },
        expected(
            r#"select * from "wizard" full join "spell" on "spell"."wizard_id" = "wizard"."id" order by "wizard"."first_name""#,
            params![],
        ),
        expected(
            r#"select * from "wizard" full join "spell" on "spell"."wizard_id" = "wizard"."id" order by "wizard"."first_name""#,
            params![],
        ),
    );
}

#[test]
fn should_cross_join_a_table() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .cross_join("spell")
                .select_all()
                .order_by("wizard.first_name")
                .compile()
        },
        expected(
            r#"select * from "wizard" cross join "spell" order by "wizard"."first_name""#,
            params![],
        ),
        expected(
            r#"select * from "wizard" cross join "spell" order by "wizard"."first_name""#,
            params![],
        ),
    );
}

#[test]
fn should_inner_join_a_subquery() {
    let expected_sql = concat!(
        r#"select * from "wizard" "#,
        r#"inner join (select "wizard_id" as "wid", "name" from "spell") as "s" "#,
        r#"on "s"."wid" = "wizard"."id" "#,
        r#"order by "wizard"."first_name""#,
    );
    test_sql(
        |db| {
            db.select_from("wizard")
                .inner_join(
                    db.select_from("spell").select(["wizard_id as wid", "name"]).as_("s"),
                    "s.wid",
                    "wizard.id",
                )
                .select_all()
                .order_by("wizard.first_name")
                .compile()
        },
        expected(expected_sql, params![]),
        expected(expected_sql, params![]),
    );
}

#[test]
fn should_left_join_a_subquery() {
    let expected_sql = concat!(
        r#"select * from "wizard" "#,
        r#"left join (select "wizard_id" as "wid", "name" from "spell") as "s" "#,
        r#"on "s"."wid" = "wizard"."id" "#,
        r#"order by "wizard"."first_name""#,
    );
    test_sql(
        |db| {
            db.select_from("wizard")
                .left_join(
                    db.select_from("spell").select(["wizard_id as wid", "name"]).as_("s"),
                    "s.wid",
                    "wizard.id",
                )
                .select_all()
                .order_by("wizard.first_name")
                .compile()
        },
        expected(expected_sql, params![]),
        expected(expected_sql, params![]),
    );
}
