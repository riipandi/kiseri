//! Kysely's `merge.test.ts`, for Postgres: the `using` forms (line 39), `when matched and`
//! (226), `update set` (316), `insert` (513), several `when` branches (989), and `returning`
//! with `merge_action()` (1165). SQLite has no `merge`, so its compiler refuses the query.
//!
//! The tables are `wizard` for Kysely's `person` and `owl` for `pet`. Skipped: the `modifyEnd`
//! case (no `modify_end`), the `mssql` and `mysql` columns, the cases that read the rows the merge
//! changed (the Postgres test in `kiseri-postgres` runs the merge), and `thenUpdate` with a
//! callback that edits an update builder (`then_update_set` takes a closure of its own).

#[macro_use]
mod common;

use common::{expected, test_sql_postgres};
use kiseri::{Error, Kiseri};

fn compile_only_sqlite() -> Kiseri {
    Kiseri::new(kiseri_sqlite::SqliteDialect::compile_only())
}

// using

#[test]
fn should_merge_using_a_table_when_matched_then_delete() {
    test_sql_postgres(
        |db| {
            db.merge_into("wizard")
                .using("owl", "owl.wizard_id", "wizard.id")
                .when_matched()
                .then_delete()
                .compile()
        },
        expected(
            r#"merge into "wizard" using "owl" on "owl"."wizard_id" = "wizard"."id" when matched then delete"#,
            params![],
        ),
    );
}

#[test]
fn should_merge_using_an_aliased_table() {
    test_sql_postgres(
        |db| {
            db.merge_into("wizard as w")
                .using("owl as o", "o.wizard_id", "w.id")
                .when_matched()
                .then_delete()
                .compile()
        },
        expected(
            r#"merge into "wizard" as "w" using "owl" as "o" on "o"."wizard_id" = "w"."id" when matched then delete"#,
            params![],
        ),
    );
}

#[test]
fn should_merge_using_a_table_with_a_complex_on() {
    test_sql_postgres(
        |db| {
            db.merge_into("wizard")
                .using_on("owl", |on| {
                    on.on_ref("owl.wizard_id", "=", "wizard.id")
                        .on("owl.name", "=", "Hedwig")
                })
                .when_matched()
                .then_delete()
                .compile()
        },
        expected(
            r#"merge into "wizard" using "owl" on "owl"."wizard_id" = "wizard"."id" and "owl"."name" = $1 when matched then delete"#,
            params!["Hedwig"],
        ),
    );
}

#[test]
fn should_merge_using_a_subquery() {
    test_sql_postgres(
        |db| {
            db.merge_into("wizard")
                .using(
                    db.select_from("owl").select(["wizard_id", "name"]).as_("o"),
                    "o.wizard_id",
                    "wizard.id",
                )
                .when_matched()
                .then_delete()
                .compile()
        },
        expected(
            r#"merge into "wizard" using (select "wizard_id", "name" from "owl") as "o" on "o"."wizard_id" = "wizard"."id" when matched then delete"#,
            params![],
        ),
    );
}

#[test]
fn should_merge_with_a_common_table_expression() {
    test_sql_postgres(
        |db| {
            db.with(
                "hedwig",
                db.select_from("owl")
                    .select("wizard_id")
                    .and_where("name", "=", "Hedwig"),
            )
            .merge_into("wizard")
            .using("hedwig", "hedwig.wizard_id", "wizard.id")
            .when_matched()
            .then_delete()
            .compile()
        },
        expected(
            r#"with "hedwig" as (select "wizard_id" from "owl" where "name" = $1) merge into "wizard" using "hedwig" on "hedwig"."wizard_id" = "wizard"."id" when matched then delete"#,
            params!["Hedwig"],
        ),
    );
}

// when matched and

#[test]
fn should_merge_when_matched_and_a_simple_binary() {
    test_sql_postgres(
        |db| {
            db.merge_into("wizard")
                .using("owl", "owl.wizard_id", "wizard.id")
                .when_matched_and("wizard.house", "=", "Gryffindor")
                .then_delete()
                .compile()
        },
        expected(
            r#"merge into "wizard" using "owl" on "owl"."wizard_id" = "wizard"."id" when matched and "wizard"."house" = $1 then delete"#,
            params!["Gryffindor"],
        ),
    );
}

#[test]
fn should_merge_when_matched_and_a_reference() {
    test_sql_postgres(
        |db| {
            db.merge_into("wizard")
                .using("owl", "owl.wizard_id", "wizard.id")
                .when_matched_and_ref("wizard.first_name", "=", "owl.name")
                .then_delete()
                .compile()
        },
        expected(
            r#"merge into "wizard" using "owl" on "owl"."wizard_id" = "wizard"."id" when matched and "wizard"."first_name" = "owl"."name" then delete"#,
            params![],
        ),
    );
}

#[test]
fn should_merge_when_matched_and_a_complex_and() {
    test_sql_postgres(
        |db| {
            db.merge_into("wizard")
                .using("owl", "owl.wizard_id", "wizard.id")
                .when_matched_and_expr(|eb| {
                    eb.and([
                        eb.cmp("wizard.house", "=", "Gryffindor"),
                        eb.cmp_ref("wizard.first_name", "=", "owl.name"),
                    ])
                })
                .then_delete()
                .compile()
        },
        expected(
            r#"merge into "wizard" using "owl" on "owl"."wizard_id" = "wizard"."id" when matched and ("wizard"."house" = $1 and "wizard"."first_name" = "owl"."name") then delete"#,
            params!["Gryffindor"],
        ),
    );
}

#[test]
fn should_merge_when_matched_and_a_complex_or() {
    test_sql_postgres(
        |db| {
            db.merge_into("wizard")
                .using("owl", "owl.wizard_id", "wizard.id")
                .when_matched_and_expr(|eb| {
                    eb.or([
                        eb.cmp("wizard.house", "=", "Gryffindor"),
                        eb.cmp_ref("wizard.first_name", "=", "owl.name"),
                    ])
                })
                .then_delete()
                .compile()
        },
        expected(
            r#"merge into "wizard" using "owl" on "owl"."wizard_id" = "wizard"."id" when matched and ("wizard"."house" = $1 or "wizard"."first_name" = "owl"."name") then delete"#,
            params!["Gryffindor"],
        ),
    );
}

#[test]
fn should_merge_when_matched_then_do_nothing() {
    test_sql_postgres(
        |db| {
            db.merge_into("wizard")
                .using("owl", "owl.wizard_id", "wizard.id")
                .when_matched()
                .then_do_nothing()
                .compile()
        },
        expected(
            r#"merge into "wizard" using "owl" on "owl"."wizard_id" = "wizard"."id" when matched then do nothing"#,
            params![],
        ),
    );
}

// update

#[test]
fn should_merge_when_matched_then_update_set_a_value() {
    test_sql_postgres(
        |db| {
            db.merge_into("wizard")
                .using("owl", "owl.wizard_id", "wizard.id")
                .when_matched()
                .then_update_set(|set| set.set("middle_name", "owl owner"))
                .compile()
        },
        expected(
            r#"merge into "wizard" using "owl" on "owl"."wizard_id" = "wizard"."id" when matched then update set "middle_name" = $1"#,
            params!["owl owner"],
        ),
    );
}

#[test]
fn should_merge_when_matched_then_update_set_a_reference_and_an_expression() {
    test_sql_postgres(
        |db| {
            db.merge_into("wizard")
                .using("owl", "owl.wizard_id", "wizard.id")
                .when_matched()
                .then_update_set(|set| {
                    set.set_expr("first_name", |eb| eb.ref_("wizard.last_name"))
                        .set_expr("last_name", |eb| eb.ref_("owl.name"))
                        .set("house", "Ravenclaw")
                })
                .compile()
        },
        expected(
            r#"merge into "wizard" using "owl" on "owl"."wizard_id" = "wizard"."id" when matched then update set "first_name" = "wizard"."last_name", "last_name" = "owl"."name", "house" = $1"#,
            params!["Ravenclaw"],
        ),
    );
}

#[test]
fn should_merge_when_matched_and_then_update_set_a_function() {
    test_sql_postgres(
        |db| {
            db.merge_into("wizard")
                .using("owl", "owl.wizard_id", "wizard.id")
                .when_matched_and("owl.name", "=", "Hedwig")
                .then_update_set(|set| set.set_expr("first_name", |eb| eb.fn_().call("upper", ["owl.name"])))
                .compile()
        },
        expected(
            r#"merge into "wizard" using "owl" on "owl"."wizard_id" = "wizard"."id" when matched and "owl"."name" = $1 then update set "first_name" = upper("owl"."name")"#,
            params!["Hedwig"],
        ),
    );
}

// insert

#[test]
fn should_merge_when_not_matched_then_insert_values() {
    test_sql_postgres(
        |db| {
            db.merge_into("wizard")
                .using_on("owl", |on| {
                    on.on_ref("owl.wizard_id", "=", "wizard.id")
                        .on("owl.name", "=", "Errol")
                })
                .when_not_matched()
                .then_insert_values(|set| {
                    set.set("house", "Gryffindor")
                        .set("first_name", "Ron")
                        .set("middle_name", "Bilius")
                        .set("last_name", "Weasley")
                })
                .compile()
        },
        expected(
            r#"merge into "wizard" using "owl" on "owl"."wizard_id" = "wizard"."id" and "owl"."name" = $1 when not matched then insert ("house", "first_name", "middle_name", "last_name") values ($2, $3, $4, $5)"#,
            params!["Errol", "Gryffindor", "Ron", "Bilius", "Weasley"],
        ),
    );
}

#[test]
fn should_merge_when_not_matched_and_a_simple_binary_then_insert_values() {
    test_sql_postgres(
        |db| {
            db.merge_into("wizard")
                .using("owl", "owl.wizard_id", "wizard.id")
                .when_not_matched_and("owl.name", "=", "Pigwidgeon")
                .then_insert_values(|set| set.set("house", "Gryffindor").set("first_name", "Ron"))
                .compile()
        },
        expected(
            r#"merge into "wizard" using "owl" on "owl"."wizard_id" = "wizard"."id" when not matched and "owl"."name" = $1 then insert ("house", "first_name") values ($2, $3)"#,
            params!["Pigwidgeon", "Gryffindor", "Ron"],
        ),
    );
}

#[test]
fn should_merge_when_not_matched_and_a_reference_then_insert_values() {
    test_sql_postgres(
        |db| {
            db.merge_into("wizard")
                .using("owl", "owl.wizard_id", "wizard.id")
                .when_not_matched_and_ref("owl.name", "=", "owl.species")
                .then_insert_values(|set| set.set_expr("first_name", |eb| eb.ref_("owl.name")))
                .compile()
        },
        expected(
            r#"merge into "wizard" using "owl" on "owl"."wizard_id" = "wizard"."id" when not matched and "owl"."name" = "owl"."species" then insert ("first_name") values ("owl"."name")"#,
            params![],
        ),
    );
}

#[test]
fn should_merge_when_not_matched_and_an_expression_then_do_nothing() {
    test_sql_postgres(
        |db| {
            db.merge_into("wizard")
                .using("owl", "owl.wizard_id", "wizard.id")
                .when_not_matched_and_expr(|eb| {
                    eb.or([eb.cmp("owl.name", "=", "Hedwig"), eb.cmp("owl.name", "=", "Errol")])
                })
                .then_do_nothing()
                .compile()
        },
        expected(
            r#"merge into "wizard" using "owl" on "owl"."wizard_id" = "wizard"."id" when not matched and ("owl"."name" = $1 or "owl"."name" = $2) then do nothing"#,
            params!["Hedwig", "Errol"],
        ),
    );
}

// several whens and returning

#[test]
fn should_merge_with_several_whens() {
    test_sql_postgres(
        |db| {
            db.merge_into("wizard")
                .using("owl", "owl.wizard_id", "wizard.id")
                .when_matched()
                .then_delete()
                .when_not_matched()
                .then_insert_values(|set| {
                    set.set("house", "Slytherin")
                        .set_expr("first_name", |eb| eb.ref_("owl.name"))
                        .set("middle_name", "the")
                        .set_expr("last_name", |eb| eb.ref_("owl.species"))
                })
                .compile()
        },
        expected(
            r#"merge into "wizard" using "owl" on "owl"."wizard_id" = "wizard"."id" when matched then delete when not matched then insert ("house", "first_name", "middle_name", "last_name") values ($1, "owl"."name", $2, "owl"."species")"#,
            params!["Slytherin", "the"],
        ),
    );
}

#[test]
fn should_merge_when_matched_then_delete_returning_a_column() {
    test_sql_postgres(
        |db| {
            db.merge_into("owl")
                .using("wizard", "owl.wizard_id", "wizard.id")
                .when_matched()
                .then_delete()
                .returning("owl.id")
                .compile()
        },
        expected(
            r#"merge into "owl" using "wizard" on "owl"."wizard_id" = "wizard"."id" when matched then delete returning "owl"."id""#,
            params![],
        ),
    );
}

#[test]
fn should_merge_returning_merge_action_and_a_column() {
    test_sql_postgres(
        |db| {
            db.merge_into("owl")
                .using("wizard", "owl.wizard_id", "wizard.id")
                .when_matched()
                .then_update_set(|set| set.set_expr("name", |eb| eb.fn_().call("upper", ["wizard.first_name"])))
                .when_not_matched()
                .then_insert_values(|set| {
                    set.set_expr("name", |eb| eb.ref_("wizard.first_name"))
                        .set_expr("wizard_id", |eb| eb.ref_("wizard.id"))
                        .set("species", "owl")
                })
                .when_not_matched_by_source()
                .then_delete()
                .returning_expr(|eb| [eb.fn_().call("merge_action", ()).as_("action")])
                .returning("owl.name")
                .compile()
        },
        expected(
            r#"merge into "owl" using "wizard" on "owl"."wizard_id" = "wizard"."id" when matched then update set "name" = upper("wizard"."first_name") when not matched then insert ("name", "wizard_id", "species") values ("wizard"."first_name", "wizard"."id", $1) when not matched by source then delete returning merge_action() as "action", "owl"."name""#,
            params!["owl"],
        ),
    );
}

#[test]
fn should_merge_when_not_matched_by_source_and_a_condition() {
    test_sql_postgres(
        |db| {
            db.merge_into("owl")
                .using("wizard", "owl.wizard_id", "wizard.id")
                .when_not_matched_by_source_and("owl.species", "=", "barn owl")
                .then_delete()
                .when_not_matched_by_source_and_ref("owl.name", "=", "owl.species")
                .then_do_nothing()
                .when_not_matched_by_source_and_expr(|eb| eb.cmp("owl.id", ">", 3))
                .then_update_set(|set| set.set("name", "Hedwig"))
                .returning_all()
                .compile()
        },
        expected(
            r#"merge into "owl" using "wizard" on "owl"."wizard_id" = "wizard"."id" when not matched by source and "owl"."species" = $1 then delete when not matched by source and "owl"."name" = "owl"."species" then do nothing when not matched by source and "owl"."id" > $2 then update set "name" = $3 returning *"#,
            params!["barn owl", 3, "Hedwig"],
        ),
    );
}

// errors

#[test]
fn a_merge_with_no_when_is_invalid() {
    common::test_sql_postgres_error(
        |db| {
            db.merge_into("wizard")
                .using("owl", "owl.wizard_id", "wizard.id")
                .compile()
        },
        |error| matches!(error, Error::InvalidMerge { .. }),
    );
}

#[test]
fn an_update_or_an_insert_with_no_column_is_invalid() {
    common::test_sql_postgres_error(
        |db| {
            db.merge_into("wizard")
                .using("owl", "owl.wizard_id", "wizard.id")
                .when_matched()
                .then_update_set(|set| set)
                .compile()
        },
        |error| matches!(error, Error::InvalidMerge { .. }),
    );
    common::test_sql_postgres_error(
        |db| {
            db.merge_into("wizard")
                .using("owl", "owl.wizard_id", "wizard.id")
                .when_not_matched()
                .then_insert_values(|set| set)
                .compile()
        },
        |error| matches!(error, Error::InvalidMerge { .. }),
    );
}

#[test]
fn a_using_with_no_condition_is_an_invalid_join() {
    common::test_sql_postgres_error(
        |db| {
            db.merge_into("wizard")
                .using_on("owl", |on| on)
                .when_matched()
                .then_delete()
                .compile()
        },
        |error| matches!(error, Error::InvalidJoin { .. }),
    );
}

#[test]
fn a_malformed_target_or_source_returns_its_error() {
    common::test_sql_postgres_error(
        |db| {
            db.merge_into("a.b.c")
                .using("owl", "owl.wizard_id", "wizard.id")
                .when_matched()
                .then_delete()
                .compile()
        },
        |error| matches!(error, Error::InvalidReference { .. }),
    );
    common::test_sql_postgres_error(
        |db| {
            db.merge_into("wizard")
                .using("a.b.c", "owl.wizard_id", "wizard.id")
                .when_matched()
                .then_delete()
                .compile()
        },
        |error| matches!(error, Error::InvalidReference { .. }),
    );
}

#[test]
fn the_target_and_the_source_are_quoted_identifiers() {
    test_sql_postgres(
        |db| {
            db.merge_into(r#"wizard"; drop table owl; --"#)
                .using(r#"owl"x"#, "owl.wizard_id", "wizard.id")
                .when_matched()
                .then_update_set(|set| set.set(r#"na"me"#, 1))
                .compile()
        },
        expected(
            r#"merge into "wizard""; drop table owl; --" using "owl""x" on "owl"."wizard_id" = "wizard"."id" when matched then update set "na""me" = $1"#,
            params![1],
        ),
    );
}

#[test]
fn sqlite_refuses_merge_into() {
    match compile_only_sqlite()
        .merge_into("wizard")
        .using("owl", "owl.wizard_id", "wizard.id")
        .when_matched()
        .then_delete()
        .compile()
    {
        Err(Error::UnsupportedClause { clause, dialect }) => assert_eq!((clause, dialect), ("`merge into`", "SQLite")),
        other => panic!("expected UnsupportedClause, got {other:?}"),
    }
}
