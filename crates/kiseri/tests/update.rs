//! Kysely's `update.test.ts`, for SQLite and Postgres: `ported 14 / skipped 11 of 25`.
//!
//! `set({ a, b })` with several columns is one `set` call per column here, and `set((eb) => ...)`
//! is `set_expr(column, |eb| ...)`, so the call differs and the SQL is the same. Kysely runs
//! "should update one row using an expression" on Postgres only; SQLite also has `||`, so both
//! dialects are checked. Kysely runs "should update using a from clause and a join" on Postgres
//! only; SQLite also takes a join inside `from`, so both are checked.
//!
//! Skipped, with the feature each waits for:
//!
//! - `undefined` values, which a Rust call cannot hold: "should update one row while ignoring
//!   undefined values" (the same call as "should update one row")
//! - `returning_all` for one table: "should update some rows and return joined rows when
//!   `returningAll` is used"
//! - `order_by` and `limit` on an update with `returning`, which MySQL refuses and Kysely runs on
//!   MariaDB only: "should order and limit the amount of updated rows and return"
//! - a subquery in the list of tables of `update_table`: "should join expressions" (the list takes
//!   table names only)
//! - CTEs: "should create an update query that uses a CTE"
//! - `top`, `output`, and `from` after an aliased `update_table`, which only MSSQL has (no SQLite
//!   or Postgres expectation): "should update one row with table alias in from clause", "should
//!   update using a from clause and a join" (MSSQL), "should update top", "should update top
//!   percent", "should update some rows and return updated rows when `output` is used", "should
//!   update rows using `from` and return target table values when `output` is used"

#[macro_use]
mod common;

use kiseri::sql;

use kiseri::Error;

use common::{
    expected, lines, refused, test_error, test_sql, test_sql_mysql_error, test_sql_mysql_only, test_sql_without_mysql,
};
use kiseri::query_compiler::Clause;

#[test]
fn should_update_one_row() {
    test_sql(
        |db| {
            db.update_table("wizard")
                .set("first_name", "Neville")
                .set("last_name", "Longbottom")
                .and_where("house_id", "=", 1)
                .compile()
        },
        expected(
            r#"update "wizard" set "first_name" = $1, "last_name" = $2 where "house_id" = $3"#,
            params!["Neville", "Longbottom", 1],
        ),
        expected(
            r#"update "wizard" set "first_name" = ?, "last_name" = ? where "house_id" = ?"#,
            params!["Neville", "Longbottom", 1],
        ),
    );
}

#[test]
fn should_update_one_row_using_the_key_value_variant_of_set_method() {
    test_sql(
        |db| {
            db.update_table("wizard")
                .set("first_name", "Neville")
                .set(sql::ref_("last_name"), "Longbottom")
                .set("house_id", sql::val(3))
                .and_where("house_id", "=", 1)
                .compile()
        },
        expected(
            r#"update "wizard" set "first_name" = $1, "last_name" = $2, "house_id" = $3 where "house_id" = $4"#,
            params!["Neville", "Longbottom", 3, 1],
        ),
        expected(
            r#"update "wizard" set "first_name" = ?, "last_name" = ?, "house_id" = ? where "house_id" = ?"#,
            params!["Neville", "Longbottom", 3, 1],
        ),
    );
}

#[test]
fn should_update_one_row_with_table_alias() {
    test_sql(
        |db| {
            db.update_table("wizard as w")
                .set("first_name", "Neville")
                .set("last_name", "Longbottom")
                .and_where("w.house_id", "=", 1)
                .compile()
        },
        expected(
            r#"update "wizard" as "w" set "first_name" = $1, "last_name" = $2 where "w"."house_id" = $3"#,
            params!["Neville", "Longbottom", 1],
        ),
        expected(
            r#"update "wizard" as "w" set "first_name" = ?, "last_name" = ? where "w"."house_id" = ?"#,
            params!["Neville", "Longbottom", 1],
        ),
    );
}

#[test]
fn should_update_one_row_using_a_subquery() {
    test_sql(
        |db| {
            db.update_table("wizard")
                .set(
                    "last_name",
                    db.select_from("spell")
                        .select("name")
                        .and_where_ref("wizard.id", "=", "wizard_id"),
                )
                .and_where("first_name", "=", "Hermione")
                .compile()
        },
        expected(
            concat!(
                r#"update "wizard" set "last_name" = "#,
                r#"(select "name" from "spell" where "wizard"."id" = "wizard_id") where "first_name" = $1"#,
            ),
            params!["Hermione"],
        ),
        expected(
            concat!(
                r#"update "wizard" set "last_name" = "#,
                r#"(select "name" from "spell" where "wizard"."id" = "wizard_id") where "first_name" = ?"#,
            ),
            params!["Hermione"],
        ),
    );
}

#[test]
fn should_update_one_row_using_an_expression() {
    test_sql(
        |db| {
            db.update_table("wizard")
                .set_expr("first_name", |eb| eb.cmp("first_name", "||", "2"))
                .and_where("first_name", "=", "Hermione")
                .compile()
        },
        expected(
            r#"update "wizard" set "first_name" = "first_name" || $1 where "first_name" = $2"#,
            params!["2", "Hermione"],
        ),
        expected(
            r#"update "wizard" set "first_name" = "first_name" || ? where "first_name" = ?"#,
            params!["2", "Hermione"],
        ),
    );
}

#[test]
fn should_update_one_row_using_a_column_expression_next_to_values() {
    test_sql(
        |db| {
            db.update_table("wizard")
                .set("house_id", 3)
                .set_expr("last_name", |eb| eb.ref_("first_name"))
                .set_expr("first_name", |eb| eb.val("Neville"))
                .compile()
        },
        expected(
            r#"update "wizard" set "house_id" = $1, "last_name" = "first_name", "first_name" = $2"#,
            params![3, "Neville"],
        ),
        expected(
            r#"update "wizard" set "house_id" = ?, "last_name" = "first_name", "first_name" = ?"#,
            params![3, "Neville"],
        ),
    );
}

#[test]
fn should_update_one_row_using_a_raw_expression() {
    test_sql(
        |db| {
            db.update_table("wizard")
                .set("last_name", sql::ref_("first_name"))
                .and_where("first_name", "=", "Hermione")
                .compile()
        },
        expected(
            r#"update "wizard" set "last_name" = "first_name" where "first_name" = $1"#,
            params!["Hermione"],
        ),
        expected(
            r#"update "wizard" set "last_name" = "first_name" where "first_name" = ?"#,
            params!["Hermione"],
        ),
    );
}

#[test]
fn should_update_some_rows_and_return_updated_rows_when_returning_is_used() {
    let build = |db: &kiseri::Kiseri| {
        db.update_table("wizard")
            .set("last_name", "Longbottom")
            .and_where("house_id", "=", 2)
            .returning(["first_name", "last_name"])
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            r#"update "wizard" set "last_name" = $1 where "house_id" = $2 returning "first_name", "last_name""#,
            params!["Longbottom", 2],
        ),
        expected(
            r#"update "wizard" set "last_name" = ? where "house_id" = ? returning "first_name", "last_name""#,
            params!["Longbottom", 2],
        ),
    );
    test_sql_mysql_error(build, refused(Clause::UpdateReturning));
}

#[test]
fn should_update_some_rows_and_join_a_table_when_from_is_called() {
    let build = |db: &kiseri::Kiseri| {
        db.update_table("wizard")
            .from("spell")
            .set_expr("first_name", |eb| eb.ref_("spell.name"))
            .and_where_ref("spell.wizard_id", "=", "wizard.id")
            .and_where("wizard.first_name", "=", "Hermione")
            .returning("first_name")
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            lines(&[
                r#"update "wizard" set "first_name" = "spell"."name" from "spell""#,
                r#"where "spell"."wizard_id" = "wizard"."id" and "wizard"."first_name" = $1"#,
                r#"returning "first_name""#,
            ]),
            params!["Hermione"],
        ),
        expected(
            lines(&[
                r#"update "wizard" set "first_name" = "spell"."name" from "spell""#,
                r#"where "spell"."wizard_id" = "wizard"."id" and "wizard"."first_name" = ?"#,
                r#"returning "first_name""#,
            ]),
            params!["Hermione"],
        ),
    );
    test_sql_mysql_error(build, refused(Clause::UpdateFrom));
}

#[test]
fn should_update_using_a_from_clause_and_a_join() {
    let sql_text = |placeholder: &str| {
        lines(&[
            r#"update "spell" as "s" set "name" = coalesce("wizard"."first_name","#,
            &format!(r#"{placeholder}) from "spell" inner join "wizard" on "wizard"."id" = "spell"."wizard_id""#),
            r#"where "s"."id" = "spell"."id""#,
        ])
    };
    let build = |db: &kiseri::Kiseri| {
        db.update_table("spell as s")
            .from("spell")
            .and_where_ref("s.id", "=", "spell.id")
            .inner_join("wizard", "wizard.id", "spell.wizard_id")
            .set_expr("name", |eb| eb.fn_().coalesce(("wizard.first_name", eb.val(""))))
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(sql_text("$1"), params![""]),
        expected(sql_text("?"), params![""]),
    );
    test_sql_mysql_error(build, refused(Clause::UpdateFrom));
}

#[test]
fn from_takes_a_subquery_and_more_tables_and_the_joins_take_a_callback() {
    let sql_text = lines(&[
        r#"update "wizard" set "house_id" = "h"."id" from (select "id", "name" from "house") as "h", "spell""#,
        r#"left join "artifact" on "artifact"."spell_id" = "spell"."id" and "artifact"."label" = "#,
    ]);
    let build = |db: &kiseri::Kiseri| {
        db.update_table("wizard")
            .from(db.select_from("house").select(["id", "name"]).as_("h"))
            .from("spell")
            .left_join_on("artifact", |join| {
                join.on_ref("artifact.spell_id", "=", "spell.id")
                    .on("artifact.label", "=", "Elder Wand")
            })
            .set_expr("house_id", |eb| eb.ref_("h.id"))
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(format!("{sql_text}$1"), params!["Elder Wand"]),
        expected(format!("{sql_text}?"), params!["Elder Wand"]),
    );
    test_sql_mysql_error(build, refused(Clause::UpdateFrom));
}

#[test]
fn a_join_without_from_does_not_compile() {
    test_error(
        |db| {
            db.update_table("wizard")
                .inner_join("spell", "spell.wizard_id", "wizard.id")
                .set("year", 1)
                .compile()
        },
        |error| matches!(error, Error::InvalidJoin { message } if message.contains("`from`")),
    );
}

#[test]
fn should_order_and_limit_the_amount_of_updated_rows() {
    test_sql_mysql_only(
        |db| {
            db.update_table("wizard")
                .set("first_name", "Neville")
                .order_by("first_name")
                .limit(2)
                .compile()
        },
        Clause::UpdateOrderByLimit,
        expected(
            "update `wizard` set `first_name` = ? order by `first_name` limit ?",
            params!["Neville", 2],
        ),
    );
}

#[test]
fn an_update_takes_a_limit_alone_and_orders_by_several_columns() {
    test_sql_mysql_only(
        |db| {
            db.update_table("wizard")
                .set("year", 2)
                .and_where("house_id", "=", 1)
                .order_by("last_name")
                .order_by(("first_name", "desc"))
                .limit(3)
                .compile()
        },
        Clause::UpdateOrderByLimit,
        expected(
            "update `wizard` set `year` = ? where `house_id` = ? order by `last_name`, `first_name` desc limit ?",
            params![2, 1, 3],
        ),
    );
    test_sql_mysql_only(
        |db| db.update_table("wizard").set("year", 2).limit(1).compile(),
        Clause::UpdateOrderByLimit,
        expected("update `wizard` set `year` = ? limit ?", params![2, 1]),
    );
}

#[test]
fn should_update_joined_table_using_set_column_value() {
    test_sql_mysql_only(
        |db| {
            db.update_table(["wizard", "spell"])
                .set("wizard.first_name", "Neville")
                .set("spell.name", "Lumos")
                .and_where("wizard.first_name", "=", "Harry")
                .and_where_ref("wizard.id", "=", "spell.wizard_id")
                .compile()
        },
        Clause::MultiTableUpdate,
        expected(
            "update `wizard`, `spell` set `wizard`.`first_name` = ?, `spell`.`name` = ? where `wizard`.`first_name` = ? and `wizard`.`id` = `spell`.`wizard_id`",
            params!["Neville", "Lumos", "Harry"],
        ),
    );
}

#[test]
fn should_update_joined_aliased_table() {
    test_sql_mysql_only(
        |db| {
            db.update_table(["wizard as w", "spell as s"])
                .set("w.first_name", "Neville")
                .set("s.name", "Lumos")
                .and_where("w.first_name", "=", "Harry")
                .and_where_ref("w.id", "=", "s.wizard_id")
                .compile()
        },
        Clause::MultiTableUpdate,
        expected(
            "update `wizard` as `w`, `spell` as `s` set `w`.`first_name` = ?, `s`.`name` = ? where `w`.`first_name` = ? and `w`.`id` = `s`.`wizard_id`",
            params!["Neville", "Lumos", "Harry"],
        ),
    );
}

#[test]
fn should_update_joined_table_with_one_assignment() {
    test_sql_mysql_only(
        |db| {
            db.update_table(vec!["wizard", "spell"])
                .set("name", "Lumos")
                .and_where("wizard.first_name", "=", "Harry")
                .and_where_ref("wizard.id", "=", "spell.wizard_id")
                .compile()
        },
        Clause::MultiTableUpdate,
        expected(
            "update `wizard`, `spell` set `name` = ? where `wizard`.`first_name` = ? and `wizard`.`id` = `spell`.`wizard_id`",
            params!["Lumos", "Harry"],
        ),
    );
}

#[test]
fn an_empty_list_of_tables_is_an_input_error() {
    test_error(
        |db| db.update_table(Vec::<&str>::new()).set("year", 2).compile(),
        |error| matches!(error, Error::InvalidReference { reference } if reference.is_empty()),
    );
}

#[test]
fn a_list_of_one_table_is_a_single_table_update() {
    test_sql(
        |db| db.update_table(["wizard"]).set("year", 2).compile(),
        expected(r#"update "wizard" set "year" = $1"#, params![2]),
        expected(r#"update "wizard" set "year" = ?"#, params![2]),
    );
}
