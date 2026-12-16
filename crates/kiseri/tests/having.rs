//! Kysely's `having.test.ts`, for SQLite and Postgres: `ported 3 / skipped 0 of 3`.
//!
//! Kysely's `sql<number>\`count(pet.id)\`` is `sql::raw("count(pet.id)")`, which is `Clone`, so
//! one value serves the select list and `having`.

#[macro_use]
mod common;

use common::{expected, lines, test_sql};
use kiseri::sql;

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

#[test]
fn should_add_a_having_statement() {
    let text = |placeholder: &str| {
        lines(&[
            r#"select "first_name", count(spell.id) as "num_spells" from "wizard""#,
            r#"inner join "spell" on "spell"."wizard_id" = "wizard"."id" group by "first_name""#,
            &format!("having count(spell.id) > {placeholder}"),
        ])
    };
    test_sql(
        |db| {
            let spell_count = sql::raw("count(spell.id)");
            db.select_from("wizard")
                .select("first_name")
                .select_expr(|_| [spell_count.clone().as_("num_spells")])
                .inner_join("spell", "spell.wizard_id", "wizard.id")
                .group_by("first_name")
                .having(spell_count, ">", 1)
                .compile()
        },
        expected(text("$1"), params![1]),
        expected(text("?"), params![1]),
    );
}

#[test]
fn should_use_an_aggregate_function_in_a_having_statement() {
    let text = |placeholder: &str| {
        lines(&[
            r#"select "wizard"."id", count("spell"."id") as "num_spells" from "wizard""#,
            r#"inner join "spell" on "spell"."wizard_id" = "wizard"."id" group by "wizard"."id""#,
            &format!(r#"having count("spell"."id") > {placeholder}"#),
        ])
    };
    test_sql(
        |db| {
            db.select_from("wizard")
                .inner_join("spell", "spell.wizard_id", "wizard.id")
                .select("wizard.id")
                .select_expr(|eb| [eb.fn_().count("spell.id").as_("num_spells")])
                .group_by("wizard.id")
                .having(db.fn_().count("spell.id"), ">", 1)
                .compile()
        },
        expected(text("$1"), params![1]),
        expected(text("?"), params![1]),
    );
}
