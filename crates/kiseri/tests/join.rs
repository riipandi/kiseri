//! Kysely's `join.test.ts`, for SQLite and Postgres: `ported 17 / skipped 2 of 19`.
//!
//! Kysely's `join(...)` callback is `inner_join_on(table, |join| ..)`, and `join.on((eb) => ..)`
//! is `join.on_expr(|eb| ..)`. "should inner join a table using a complex `on` expression" and
//! "should inner join a table using multiple "on" statements" differ only in how the closure
//! destructures `eb`, so one test covers both. Lateral joins are Postgres only: SQLite has no
//! `lateral`, and its compiler fails with `Error::UnsupportedClause` (Kysely emits the SQL and
//! skips the case); the lateral tests check both.
//!
//! Skipped, with the feature each waits for:
//!
//! - `cross apply` and `outer apply`, which only MSSQL has (no SQLite or Postgres expectation):
//!   "should cross apply an expression", "should outer apply an expression"

#[macro_use]
mod common;

use kiseri::{Error, sql};

use common::{expected, lines, refused, test_sql, test_sql_mysql_error, test_sql_postgres, test_sql_without_mysql};
use kiseri::query_compiler::Clause;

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
    let build = |db: &kiseri::Kiseri| {
        db.select_from("wizard")
            .full_join("spell", "spell.wizard_id", "wizard.id")
            .select_all()
            .order_by("wizard.first_name")
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            r#"select * from "wizard" full join "spell" on "spell"."wizard_id" = "wizard"."id" order by "wizard"."first_name""#,
            params![],
        ),
        expected(
            r#"select * from "wizard" full join "spell" on "spell"."wizard_id" = "wizard"."id" order by "wizard"."first_name""#,
            params![],
        ),
    );
    test_sql_mysql_error(build, refused(Clause::FullJoin));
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

/// The `on` of Kysely's "complex" and "multiple" tests, with a subquery as the last operand.
fn pet_conditions(join: kiseri::query_builder::JoinBuilder) -> kiseri::query_builder::JoinBuilder {
    join.on_ref("spell.wizard_id", "=", "wizard.id")
        .on("spell.name", "in", ["Lumos", "Nox", "Accio"])
        .on_expr(|eb| {
            eb.or([
                eb.cmp("spell.kind", "=", "charm"),
                eb.cmp("kind", "=", "jinx"),
                eb.cmp(
                    eb.ref_("kind"),
                    "=",
                    eb.select_from("spell")
                        .select_expr(|_| [sql::raw("'curse'").as_("curse")])
                        .limit(1),
                ),
            ])
        })
}

#[test]
fn should_inner_join_a_table_using_a_complex_on_expression() {
    let postgres = lines(&[
        r#"select * from "wizard" inner join "spell""#,
        r#"on "spell"."wizard_id" = "wizard"."id""#,
        r#"and "spell"."name" in ($1, $2, $3)"#,
        r#"and ("spell"."kind" = $4 or "kind" = $5 or "kind" = (select 'curse' as "curse" from "spell" limit $6))"#,
        r#"order by "wizard"."first_name""#,
    ]);
    test_sql(
        |db| {
            db.select_from("wizard")
                .inner_join_on("spell", pet_conditions)
                .select_all()
                .order_by("wizard.first_name")
                .compile()
        },
        expected(postgres, params!["Lumos", "Nox", "Accio", "charm", "jinx", 1]),
        expected(
            lines(&[
                r#"select * from "wizard" inner join "spell""#,
                r#"on "spell"."wizard_id" = "wizard"."id""#,
                r#"and "spell"."name" in (?, ?, ?)"#,
                r#"and ("spell"."kind" = ? or "kind" = ? or "kind" = (select 'curse' as "curse" from "spell" limit ?))"#,
                r#"order by "wizard"."first_name""#,
            ]),
            params!["Lumos", "Nox", "Accio", "charm", "jinx", 1],
        ),
    );
}

#[test]
fn should_left_join_a_table_using_multiple_on_statements() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .left_join_on("spell", pet_conditions)
                .select_all()
                .compile()
        },
        expected(
            lines(&[
                r#"select * from "wizard" left join "spell""#,
                r#"on "spell"."wizard_id" = "wizard"."id""#,
                r#"and "spell"."name" in ($1, $2, $3)"#,
                r#"and ("spell"."kind" = $4 or "kind" = $5 or "kind" = (select 'curse' as "curse" from "spell" limit $6))"#,
            ]),
            params!["Lumos", "Nox", "Accio", "charm", "jinx", 1],
        ),
        expected(
            lines(&[
                r#"select * from "wizard" left join "spell""#,
                r#"on "spell"."wizard_id" = "wizard"."id""#,
                r#"and "spell"."name" in (?, ?, ?)"#,
                r#"and ("spell"."kind" = ? or "kind" = ? or "kind" = (select 'curse' as "curse" from "spell" limit ?))"#,
            ]),
            params!["Lumos", "Nox", "Accio", "charm", "jinx", 1],
        ),
    );
}

#[test]
fn should_right_and_full_join_a_table_in_a_callback() {
    let build = |db: &kiseri::Kiseri| {
        db.select_from("wizard")
            .right_join_on("house", |join| {
                join.on_ref("house.id", "=", "wizard.house_id")
                    .on("house.name", "=", "Gryffindor")
            })
            .full_join_on("spell", |join| join.on_ref("spell.wizard_id", "=", "wizard.id"))
            .select_all()
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            lines(&[
                r#"select * from "wizard" right join "house""#,
                r#"on "house"."id" = "wizard"."house_id" and "house"."name" = $1"#,
                r#"full join "spell" on "spell"."wizard_id" = "wizard"."id""#,
            ]),
            params!["Gryffindor"],
        ),
        expected(
            lines(&[
                r#"select * from "wizard" right join "house""#,
                r#"on "house"."id" = "wizard"."house_id" and "house"."name" = ?"#,
                r#"full join "spell" on "spell"."wizard_id" = "wizard"."id""#,
            ]),
            params!["Gryffindor"],
        ),
    );
    test_sql_mysql_error(build, refused(Clause::FullJoin));
}

#[test]
fn should_inner_join_a_table_using_exists_statements() {
    let sql_text = lines(&[
        r#"select "spell"."id" from "wizard" inner join "spell" on exists"#,
        r#"(select "id" from "spell" as "s" where "s"."id" = "spell"."id" and "s"."wizard_id" = "wizard"."id")"#,
    ]);
    test_sql(
        |db| {
            db.select_from("wizard")
                .inner_join_on("spell", |join| {
                    join.on_expr(|eb| {
                        eb.exists(
                            eb.select_from("spell as s")
                                .and_where_ref("s.id", "=", "spell.id")
                                .and_where_ref("s.wizard_id", "=", "wizard.id")
                                .select("id"),
                        )
                    })
                })
                .select("spell.id")
                .compile()
        },
        expected(&sql_text, params![]),
        expected(&sql_text, params![]),
    );
}

#[test]
fn should_left_join_a_table_using_not_exists_statements() {
    let sql_text = lines(&[
        r#"select "spell"."id" from "wizard" left join "spell" on not exists"#,
        r#"(select "id" from "spell" as "s" where "s"."id" = "spell"."id" and "s"."wizard_id" = "wizard"."id")"#,
    ]);
    test_sql(
        |db| {
            db.select_from("wizard")
                .left_join_on("spell", |join| {
                    join.on_expr(|eb| {
                        eb.not(
                            eb.exists(
                                eb.select_from("spell as s")
                                    .and_where_ref("s.id", "=", "spell.id")
                                    .and_where_ref("s.wizard_id", "=", "wizard.id")
                                    .select("id"),
                            ),
                        )
                    })
                })
                .select("spell.id")
                .compile()
        },
        expected(&sql_text, params![]),
        expected(&sql_text, params![]),
    );
}

#[test]
fn a_join_callback_with_no_condition_does_not_compile() {
    common::test_error(
        |db| {
            db.select_from("wizard")
                .inner_join_on("spell", |join| join)
                .select_all()
                .compile()
        },
        |error| matches!(error, Error::InvalidJoin { .. }),
    );
    common::test_error(
        |db| {
            db.select_from("wizard")
                .left_join_lateral(db.select_from("spell").select("name").as_("s"), |join| join)
                .select_all()
                .compile()
        },
        |error| matches!(error, Error::InvalidJoin { .. }),
    );
}

#[test]
fn a_join_callback_reports_the_first_error() {
    common::test_error(
        |db| {
            db.select_from("wizard")
                .inner_join_on("a.b.c", |join| join.on("spell.id", "lke", 1))
                .select_all()
                .compile()
        },
        |error| matches!(error, Error::InvalidReference { .. }),
    );
    common::test_error(
        |db| {
            db.select_from("wizard")
                .inner_join_on("spell", |join| join.on("spell.id", "lke", 1))
                .select_all()
                .compile()
        },
        |error| matches!(error, Error::InvalidOperator { .. }),
    );
}

fn lateral_spells(db: &kiseri::Kiseri) -> kiseri::query_builder::SelectQueryBuilder {
    db.select_from("spell")
        .select("name")
        .and_where_ref("spell.wizard_id", "=", "wizard.id")
}

/// SQLite has no `lateral`, so its compiler refuses the query.
fn assert_no_lateral_on_sqlite(build: impl Fn(&kiseri::Kiseri) -> kiseri::Result<kiseri::CompiledQuery>) {
    let db = kiseri::Kiseri::new(kiseri_sqlite::SqliteDialect::compile_only());
    match build(&db) {
        Err(Error::UnsupportedClause { clause, dialect }) => {
            assert_eq!((clause, dialect), ("a lateral join", "SQLite"));
        }
        other => panic!("expected UnsupportedClause, got {other:?}"),
    }
}

#[test]
fn should_join_an_expression_laterally() {
    let build = |db: &kiseri::Kiseri| {
        db.select_from("wizard")
            .inner_join_lateral(lateral_spells(db).as_("s"), |join| join.on_true())
            .select(["first_name", "s.name"])
            .order_by("first_name")
            .compile()
    };
    test_sql_postgres(
        build,
        expected(
            lines(&[
                r#"select "first_name", "s"."name" from "wizard" inner join lateral"#,
                r#"(select "name" from "spell" where "spell"."wizard_id" = "wizard"."id") as "s" on true"#,
                r#"order by "first_name""#,
            ]),
            params![],
        ),
    );
    assert_no_lateral_on_sqlite(build);
}

#[test]
fn should_left_join_an_expression_laterally() {
    let build = |db: &kiseri::Kiseri| {
        db.select_from("wizard")
            .left_join_lateral(lateral_spells(db).as_("s"), |join| join.on_true())
            .select(["first_name", "s.name"])
            .order_by("first_name")
            .compile()
    };
    test_sql_postgres(
        build,
        expected(
            lines(&[
                r#"select "first_name", "s"."name" from "wizard" left join lateral"#,
                r#"(select "name" from "spell" where "spell"."wizard_id" = "wizard"."id") as "s" on true"#,
                r#"order by "first_name""#,
            ]),
            params![],
        ),
    );
    assert_no_lateral_on_sqlite(build);
}

#[test]
fn should_cross_join_an_expression_laterally() {
    let build = |db: &kiseri::Kiseri| {
        db.select_from("wizard")
            .cross_join_lateral(
                db.select_from("spell")
                    .inner_join("wizard as owner", "owner.id", "spell.wizard_id")
                    .select("name")
                    .and_where_ref("owner.house_id", "=", "wizard.house_id")
                    .as_("s"),
            )
            .select(["first_name", "s.name"])
            .order_by("first_name")
            .order_by("s.name")
            .compile()
    };
    test_sql_postgres(
        build,
        expected(
            lines(&[
                r#"select "first_name", "s"."name" from "wizard" cross join lateral"#,
                r#"(select "name" from "spell" inner join "wizard" as "owner" on "owner"."id" = "spell"."wizard_id""#,
                r#"where "owner"."house_id" = "wizard"."house_id") as "s""#,
                r#"order by "first_name", "s"."name""#,
            ]),
            params![],
        ),
    );
    assert_no_lateral_on_sqlite(build);
}
