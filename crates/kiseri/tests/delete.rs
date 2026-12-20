//! Kysely's `delete.test.ts`, for SQLite and Postgres: `ported 28 / skipped 11 of 39`.
//! `modify_end` is checked in `explain.rs`.
//!
//! `using(['pet', 'toy'])` is one `using` call per table here. Kysely runs the `using` cases on
//! Postgres only, and SQLite has no `using` in a `delete`, so its compiler fails with
//! `Error::UnsupportedClause`; the tests check both. "should delete from t1 using t2, t3 returning
//! *" appears twice in Kysely with different names, and one test covers both.
//!
//! Skipped, with the feature each waits for:
//!
//! - `order_by` and `limit` on a delete with `returning`, which MySQL refuses and Kysely runs on
//!   MariaDB only: "should order and limit the amount of deleted rows and return"
//! - the conditional `$if` helper: "conditional returning statement should add optional fields"
//! - `returning_all` for one table: "should delete from t1 using t2, t3 returning t2.*" (two
//!   cases), "should delete from t1 using t2, t3 returning t1.*, t2.*", "should delete from t1
//!   returning t1.*"
//! - streaming the deleted rows: "should delete all rows and stream returned results" (the
//!   conformance suite streams writes)
//! - `top`, `output`, which only MSSQL has (no SQLite or Postgres expectation): "should delete
//!   top", "should delete top percent", "should return deleted rows when `output` is used",
//!   "conditional `output` statement should add optional fields"

#[macro_use]
mod common;

use kiseri::{Error, sql};

use common::{
    expected, lines, refused, test_error, test_sql, test_sql_mysql, test_sql_mysql_error, test_sql_mysql_only,
    test_sql_postgres, test_sql_without_mysql,
};
use kiseri::query_compiler::Clause;

#[test]
fn should_delete_one_row() {
    test_sql(
        |db| db.delete_from("wizard").and_where("house_id", "=", 1).compile(),
        expected(r#"delete from "wizard" where "house_id" = $1"#, params![1]),
        expected(r#"delete from "wizard" where "house_id" = ?"#, params![1]),
    );
}

#[test]
fn should_delete_two_rows() {
    test_sql(
        |db| {
            db.delete_from("wizard")
                .and_where_expr(|eb| {
                    eb.or([
                        eb.cmp("first_name", "=", "Hermione"),
                        eb.cmp("first_name", "=", "Harry"),
                    ])
                })
                .compile()
        },
        expected(
            r#"delete from "wizard" where ("first_name" = $1 or "first_name" = $2)"#,
            params!["Hermione", "Harry"],
        ),
        expected(
            r#"delete from "wizard" where ("first_name" = ? or "first_name" = ?)"#,
            params!["Hermione", "Harry"],
        ),
    );
}

#[test]
fn should_delete_zero_rows() {
    test_sql(
        |db| db.delete_from("wizard").and_where("first_name", "=", "Peter").compile(),
        expected(r#"delete from "wizard" where "first_name" = $1"#, params!["Peter"]),
        expected(r#"delete from "wizard" where "first_name" = ?"#, params!["Peter"]),
    );
}

#[test]
fn should_return_deleted_rows_when_returning_is_used() {
    let build = |db: &kiseri::Kiseri| {
        db.delete_from("wizard")
            .and_where("house_id", "=", 2)
            .returning(["first_name", "last_name as last"])
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            r#"delete from "wizard" where "house_id" = $1 returning "first_name", "last_name" as "last""#,
            params![2],
        ),
        expected(
            r#"delete from "wizard" where "house_id" = ? returning "first_name", "last_name" as "last""#,
            params![2],
        ),
    );
    test_sql_mysql_error(build, refused(Clause::DeleteReturning));
}

// Kysely runs this on Postgres only.
#[test]
fn should_delete_from_t1_returning_all() {
    test_sql_postgres(
        |db| {
            db.delete_from("spell")
                .and_where("spell.kind", "=", "charm")
                .returning_all()
                .compile()
        },
        expected(
            lines(&[r#"delete from "spell""#, r#"where "spell"."kind" = $1"#, "returning *"]),
            params!["charm"],
        ),
    );
}

// Kysely runs this on Postgres only.
#[test]
fn should_delete_from_t1_returning_all_with_a_condition() {
    test_sql_postgres(
        |db| {
            db.delete_from("wizard")
                .and_where("house_id", "=", 2)
                .returning_all()
                .compile()
        },
        expected(
            lines(&[r#"delete from "wizard""#, r#"where "house_id" = $1"#, "returning *"]),
            params![2],
        ),
    );
}

/// SQLite has no `using` in a `delete`, so its compiler refuses the query.
fn assert_no_using_on_sqlite(build: impl Fn(&kiseri::Kiseri) -> kiseri::Result<kiseri::CompiledQuery>) {
    let db = kiseri::Kiseri::new(kiseri_sqlite::SqliteDialect::compile_only());
    match build(&db) {
        Err(Error::UnsupportedClause { clause, dialect }) => {
            assert_eq!((clause, dialect), ("`using` in a delete", "SQLite"));
        }
        other => panic!("expected UnsupportedClause, got {other:?}"),
    }
}

#[test]
fn should_delete_from_t1_using_t2() {
    let build = |db: &kiseri::Kiseri| {
        db.delete_from("wizard")
            .using("spell")
            .and_where_ref("spell.wizard_id", "=", "wizard.id")
            .and_where("spell.name", "=", sql::raw("'Avada Kedavra'"))
            .compile()
    };
    test_sql_postgres(
        build,
        expected(
            lines(&[
                r#"delete from "wizard" using "spell""#,
                r#"where "spell"."wizard_id" = "wizard"."id" and "spell"."name" = 'Avada Kedavra'"#,
            ]),
            params![],
        ),
    );
    assert_no_using_on_sqlite(build);
}

#[test]
fn should_delete_from_t1_using_t2_t3() {
    let build = |db: &kiseri::Kiseri| {
        db.delete_from("artifact")
            .using("spell")
            .using("wizard")
            .and_where_ref("artifact.spell_id", "=", "spell.id")
            .and_where_ref("spell.wizard_id", "=", "wizard.id")
            .and_where("artifact.weight", "=", 0)
            .compile()
    };
    test_sql_postgres(
        build,
        expected(
            lines(&[
                r#"delete from "artifact" using "spell", "wizard""#,
                r#"where "artifact"."spell_id" = "spell"."id" and "spell"."wizard_id" = "wizard"."id""#,
                r#"and "artifact"."weight" = $1"#,
            ]),
            params![0],
        ),
    );
    assert_no_using_on_sqlite(build);
}

#[test]
fn should_delete_from_t1_using_t2_t3_returning_a_column_and_returning_all() {
    let build = |db: &kiseri::Kiseri| {
        db.delete_from("artifact")
            .using("spell")
            .using("wizard")
            .and_where_ref("artifact.spell_id", "=", "spell.id")
            .and_where_ref("spell.wizard_id", "=", "wizard.id")
            .and_where("wizard.first_name", "=", "Hermione")
            .returning("spell.name")
            .compile()
    };
    let lines_for = |returning: &str| {
        lines(&[
            r#"delete from "artifact" using "spell", "wizard""#,
            r#"where "artifact"."spell_id" = "spell"."id" and "spell"."wizard_id" = "wizard"."id""#,
            r#"and "wizard"."first_name" = $1"#,
            returning,
        ])
    };
    test_sql_postgres(build, expected(lines_for(r#"returning "spell"."name""#), params!["Hermione"]));
    assert_no_using_on_sqlite(build);

    test_sql_postgres(
        |db| {
            db.delete_from("artifact")
                .using("spell")
                .using("wizard")
                .and_where_ref("artifact.spell_id", "=", "spell.id")
                .and_where_ref("spell.wizard_id", "=", "wizard.id")
                .and_where("wizard.first_name", "=", "Hermione")
                .returning_all()
                .compile()
        },
        expected(lines_for("returning *"), params!["Hermione"]),
    );
}

#[test]
fn should_delete_using_a_table_and_join_more_tables() {
    let build = |db: &kiseri::Kiseri| {
        db.delete_from("artifact")
            .using("spell")
            .inner_join("wizard", "wizard.id", "spell.wizard_id")
            .left_join_on("house", |join| {
                join.on_ref("house.id", "=", "wizard.house_id")
                    .on("house.name", "=", "Slytherin")
            })
            .and_where_ref("artifact.spell_id", "=", "spell.id")
            .compile()
    };
    test_sql_postgres(
        build,
        expected(
            lines(&[
                r#"delete from "artifact" using "spell""#,
                r#"inner join "wizard" on "wizard"."id" = "spell"."wizard_id""#,
                r#"left join "house" on "house"."id" = "wizard"."house_id" and "house"."name" = $1"#,
                r#"where "artifact"."spell_id" = "spell"."id""#,
            ]),
            params!["Slytherin"],
        ),
    );
    assert_no_using_on_sqlite(build);
}

#[test]
fn should_throw_when_joins_are_used_without_using() {
    test_error(
        |db| {
            db.delete_from("wizard")
                .inner_join("spell", "spell.wizard_id", "wizard.id")
                .and_where("spell.name", "=", "Lumos")
                .compile()
        },
        |error| matches!(error, Error::InvalidJoin { message } if message.contains("`using`")),
    );
}

#[test]
fn should_order_and_limit_the_deleted_rows() {
    test_sql_mysql_only(
        |db| db.delete_from("wizard").order_by("first_name").limit(2).compile(),
        Clause::DeleteOrderByLimit,
        expected("delete from `wizard` order by `first_name` limit ?", params![2]),
    );
}

#[test]
fn a_delete_takes_a_condition_and_orders_in_both_directions() {
    test_sql_mysql_only(
        |db| {
            db.delete_from("wizard")
                .and_where("house_id", "=", 4)
                .order_by("year")
                .order_by(("id", "desc"))
                .limit(5)
                .compile()
        },
        Clause::DeleteOrderByLimit,
        expected(
            "delete from `wizard` where `house_id` = ? order by `year`, `id` desc limit ?",
            params![4, 5],
        ),
    );
}

#[test]
fn should_delete_from_t1_using_t1_inner_join_t2() {
    test_sql_mysql(
        |db| {
            db.delete_from("wizard")
                .using("wizard")
                .inner_join("spell", "spell.wizard_id", "wizard.id")
                .and_where("spell.name", "=", "Lumos")
                .compile()
        },
        expected(
            lines(&[
                "delete from `wizard`",
                "using `wizard`",
                "inner join `spell` on `spell`.`wizard_id` = `wizard`.`id`",
                "where `spell`.`name` = ?",
            ]),
            params!["Lumos"],
        ),
    );
}

#[test]
fn should_delete_from_t1_using_t1_left_join_t2() {
    test_sql_mysql(
        |db| {
            db.delete_from("wizard")
                .using("wizard")
                .left_join("spell", "spell.wizard_id", "wizard.id")
                .and_where("spell.name", "=", "Lumos")
                .compile()
        },
        expected(
            lines(&[
                "delete from `wizard`",
                "using `wizard`",
                "left join `spell` on `spell`.`wizard_id` = `wizard`.`id`",
                "where `spell`.`name` = ?",
            ]),
            params!["Lumos"],
        ),
    );
}

#[test]
fn should_delete_from_t1_using_t1_inner_join_t2_left_join_t3() {
    test_sql_mysql(
        |db| {
            db.delete_from("wizard")
                .using("wizard")
                .inner_join("spell", "spell.wizard_id", "wizard.id")
                .left_join("artifact", "artifact.spell_id", "spell.id")
                .and_where_expr(|eb| eb.or([eb.cmp("spell.name", "=", "Lumos"), eb.cmp("artifact.count", "=", 0)]))
                .compile()
        },
        expected(
            "delete from `wizard` using `wizard` inner join `spell` on `spell`.`wizard_id` = `wizard`.`id` left join `artifact` on `artifact`.`spell_id` = `spell`.`id` where (`spell`.`name` = ? or `artifact`.`count` = ?)",
            params!["Lumos", 0],
        ),
    );
}

#[test]
fn should_delete_from_t1_using_t1_t2() {
    test_sql_mysql(
        |db| {
            db.delete_from("wizard")
                .using("wizard")
                .using("spell")
                .and_where("spell.name", "=", "Lumos")
                .compile()
        },
        expected(
            lines(&[
                "delete from `wizard`",
                "using `wizard`, `spell`",
                "where `spell`.`name` = ?",
            ]),
            params!["Lumos"],
        ),
    );
}

#[test]
fn should_delete_from_t1_using_t1_t2_with_a_join() {
    for (join, text) in [("inner", "inner join"), ("left", "left join")] {
        test_sql_mysql(
            |db| {
                let query = db.delete_from("wizard").using("wizard").using("spell");
                let query = if join == "inner" {
                    query.inner_join("artifact", "artifact.spell_id", "spell.id")
                } else {
                    query.left_join("artifact", "artifact.spell_id", "spell.id")
                };
                query.and_where("artifact.count", "=", 0).compile()
            },
            expected(
                lines(&[
                    "delete from `wizard`",
                    "using `wizard`, `spell`",
                    &format!("{text} `artifact` on `artifact`.`spell_id` = `spell`.`id`"),
                    "where `artifact`.`count` = ?",
                ]),
                params![0],
            ),
        );
    }
}

#[test]
fn should_delete_from_t1_t2_using_t1_joined_with_t2() {
    for (join, text) in [("inner", "inner join"), ("left", "left join")] {
        test_sql_mysql_only(
            |db| {
                let query = db.delete_from(["wizard", "spell"]).using("wizard");
                let query = if join == "inner" {
                    query.inner_join("spell", "spell.wizard_id", "wizard.id")
                } else {
                    query.left_join("spell", "spell.wizard_id", "wizard.id")
                };
                query.and_where("wizard.id", "=", 911).compile()
            },
            Clause::MultiTableDelete,
            expected(
                lines(&[
                    "delete from `wizard`, `spell`",
                    "using `wizard`",
                    &format!("{text} `spell` on `spell`.`wizard_id` = `wizard`.`id`"),
                    "where `wizard`.`id` = ?",
                ]),
                params![911],
            ),
        );
    }
}

#[test]
fn should_delete_from_t1_t2_using_t1_joined_with_t2_and_t3() {
    for (second, third) in [("inner", "inner"), ("inner", "left"), ("left", "left")] {
        let join = |kind: &str| format!("{kind} join");
        test_sql_mysql_only(
            |db| {
                let mut query = db.delete_from(["wizard", "spell"]).using("wizard");
                query = match second {
                    "inner" => query.inner_join("spell", "spell.wizard_id", "wizard.id"),
                    _ => query.left_join("spell", "spell.wizard_id", "wizard.id"),
                };
                query = match third {
                    "inner" => query.inner_join("artifact", "artifact.spell_id", "spell.id"),
                    _ => query.left_join("artifact", "artifact.spell_id", "spell.id"),
                };
                query.and_where("artifact.count", "=", 1000).compile()
            },
            Clause::MultiTableDelete,
            expected(
                lines(&[
                    "delete from `wizard`, `spell`",
                    "using `wizard`",
                    &format!("{} `spell` on `spell`.`wizard_id` = `wizard`.`id`", join(second)),
                    &format!("{} `artifact` on `artifact`.`spell_id` = `spell`.`id`", join(third)),
                    "where `artifact`.`count` = ?",
                ]),
                params![1000],
            ),
        );
    }
}

#[test]
fn should_delete_from_t1_t2_t3_using_t1_joined_with_t2_and_t3() {
    for (second, third) in [("inner", "inner"), ("inner", "left"), ("left", "left")] {
        let join = |kind: &str| format!("{kind} join");
        test_sql_mysql_only(
            |db| {
                let mut query = db.delete_from(["wizard", "spell", "artifact"]).using("wizard");
                query = match second {
                    "inner" => query.inner_join("spell", "spell.wizard_id", "wizard.id"),
                    _ => query.left_join("spell", "spell.wizard_id", "wizard.id"),
                };
                query = match third {
                    "inner" => query.inner_join("artifact", "artifact.spell_id", "spell.id"),
                    _ => query.left_join("artifact", "artifact.spell_id", "spell.id"),
                };
                query.and_where("artifact.count", "=", 1000).compile()
            },
            Clause::MultiTableDelete,
            expected(
                lines(&[
                    "delete from `wizard`, `spell`, `artifact`",
                    "using `wizard`",
                    &format!("{} `spell` on `spell`.`wizard_id` = `wizard`.`id`", join(second)),
                    &format!("{} `artifact` on `artifact`.`spell_id` = `spell`.`id`", join(third)),
                    "where `artifact`.`count` = ?",
                ]),
                params![1000],
            ),
        );
    }
}

#[test]
fn an_empty_list_of_tables_is_an_input_error() {
    test_error(
        |db| db.delete_from(Vec::<&str>::new()).compile(),
        |error| matches!(error, Error::InvalidReference { reference } if reference.is_empty()),
    );
}
