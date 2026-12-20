//! Kysely's `with.test.ts`, for SQLite and Postgres: `ported 8 / skipped 3 of 11`.
//!
//! Kysely's `person` is `wizard`, `pet` is `spell`, and `node` is `mentor`. Kysely runs the
//! recursive and the `materialized` cases on Postgres only; SQLite reads both (`materialized`
//! from version 3.35), so they are written for both here.
//!
//! The query of a common table expression is a select builder, so Kysely's callback form
//! `with(name, |db| ..)` is the same call as the query form, and the name callback
//! `with(|cte| cte(name).materialized(), ..)` is `with_materialized` and `with_not_materialized`.
//!
//! Skipped, with the feature each waits for:
//!
//! - the CTE builder callback: "should accept a query with CTE builder callback" (a plain name)
//! - an insert, update, or delete as the query of a CTE: "should create a with query where CTEs
//!   are inserts updates and deletes"
//! - `merge_into`: "should create a merge query with common table expressions that include writes"

#[macro_use]
mod common;

use common::{
    expected, lines, refused, test_error, test_sql, test_sql_mysql, test_sql_mysql_error, test_sql_postgres,
    test_sql_without_mysql,
};
use kiseri::Error;
use kiseri::query_compiler::Clause;

#[test]
fn should_create_a_select_query_with_common_table_expressions() {
    let (postgres, sqlite) = common::dialects(&lines(&[
        r#"with "gryffindors" as (select "id", "first_name", "house_id" from "wizard" where ("first_name" = @1 or "first_name" = @2)),"#,
        r#""ron" as (select * from "gryffindors" where "house_id" = @3) select * from "ron""#,
    ]));
    test_sql(
        |db| {
            db.with(
                "gryffindors",
                db.select_from("wizard")
                    .and_where_expr(|eb| eb.or([eb.cmp("first_name", "=", "Harry"), eb.cmp("first_name", "=", "Ron")]))
                    .select(["id", "first_name", "house_id"]),
            )
            .with("ron", db.select_from("gryffindors").and_where("house_id", "=", 1).select_all())
            .select_from("ron")
            .select_all()
            .compile()
        },
        expected(postgres, params!["Harry", "Ron", 1]),
        expected(sqlite, params!["Harry", "Ron", 1]),
    );
}

#[test]
fn should_accept_a_query_instead_of_a_callback() {
    test_sql(
        |db| {
            db.with(
                "hermione",
                db.select_from("wizard")
                    .and_where("first_name", "=", "Hermione")
                    .select(["id", "first_name", "house_id"]),
            )
            .select_from("hermione")
            .select_all()
            .compile()
        },
        expected(
            r#"with "hermione" as (select "id", "first_name", "house_id" from "wizard" where "first_name" = $1) select * from "hermione""#,
            params!["Hermione"],
        ),
        expected(
            r#"with "hermione" as (select "id", "first_name", "house_id" from "wizard" where "first_name" = ?) select * from "hermione""#,
            params!["Hermione"],
        ),
    );
}

#[test]
fn should_accept_a_query_with_column_specification() {
    test_sql(
        |db| {
            db.with(
                "luna(id, first_name)",
                db.select_from("wizard")
                    .and_where("first_name", "=", "Luna")
                    .select(["id", "first_name"]),
            )
            .select_from("luna")
            .select_all()
            .compile()
        },
        expected(
            r#"with "luna"("id", "first_name") as (select "id", "first_name" from "wizard" where "first_name" = $1) select * from "luna""#,
            params!["Luna"],
        ),
        expected(
            r#"with "luna"("id", "first_name") as (select "id", "first_name" from "wizard" where "first_name" = ?) select * from "luna""#,
            params!["Luna"],
        ),
    );
}

#[test]
fn common_table_expression_names_can_contain_columns() {
    test_sql(
        |db| {
            db.with(
                "luna( id , first_name )",
                db.select_from("wizard")
                    .and_where("first_name", "=", "Luna")
                    .select(["id", "first_name"]),
            )
            .select_from("luna")
            .select_all()
            .compile()
        },
        expected(
            r#"with "luna"("id", "first_name") as (select "id", "first_name" from "wizard" where "first_name" = $1) select * from "luna""#,
            params!["Luna"],
        ),
        expected(
            r#"with "luna"("id", "first_name") as (select "id", "first_name" from "wizard" where "first_name" = ?) select * from "luna""#,
            params!["Luna"],
        ),
    );
}

#[test]
fn recursive_common_table_expressions_can_refer_to_themselves() {
    let (postgres, sqlite) = common::dialects(&lines(&[
        r#"with recursive "ancestors"("name", "mentor") as (select "name", "mentor" from "mentor" where "name" = @1"#,
        r#"union all select "mentor"."name", "mentor"."mentor" from "mentor""#,
        r#"inner join "ancestors" on "mentor"."name" = "ancestors"."mentor") select "name" from "ancestors""#,
    ]));
    test_sql(
        |db| {
            db.with_recursive(
                "ancestors(name, mentor)",
                db.select_from("mentor")
                    .and_where("name", "=", "Harry")
                    .select(["name", "mentor"])
                    .union_all(
                        db.select_from("mentor")
                            .inner_join("ancestors", "mentor.name", "ancestors.mentor")
                            .select(["mentor.name", "mentor.mentor"]),
                    ),
            )
            .select_from("ancestors")
            .select("name")
            .compile()
        },
        expected(postgres, params!["Harry"]),
        expected(sqlite, params!["Harry"]),
    );
}

#[test]
fn with_recursive_makes_the_whole_clause_recursive() {
    test_sql(
        |db| {
            db.with("a", db.select_from("wizard").select("id"))
                .with_recursive("b", db.select_from("wizard").select("id"))
                .with("c", db.select_from("wizard").select("id"))
                .select_from("c")
                .select_all()
                .compile()
        },
        expected(
            r#"with recursive "a" as (select "id" from "wizard"), "b" as (select "id" from "wizard"), "c" as (select "id" from "wizard") select * from "c""#,
            params![],
        ),
        expected(
            r#"with recursive "a" as (select "id" from "wizard"), "b" as (select "id" from "wizard"), "c" as (select "id" from "wizard") select * from "c""#,
            params![],
        ),
    );
}

#[test]
fn should_create_a_cte_with_as_materialized() {
    let sql = r#"with "wizard_name" as materialized (select "first_name" from "wizard") select "wizard_name"."first_name" from "wizard_name" order by "first_name""#;
    let build = |db: &kiseri::Kiseri| {
        db.with_materialized("wizard_name", db.select_from("wizard").select("first_name"))
            .select_from("wizard_name")
            .select("wizard_name.first_name")
            .order_by("first_name")
            .compile()
    };
    test_sql_without_mysql(build, expected(sql, params![]), expected(sql, params![]));
    test_sql_mysql_error(build, refused(Clause::MaterializedCte));
}

#[test]
fn should_create_a_cte_with_as_not_materialized() {
    let sql = r#"with "wizard_name" as not materialized (select "first_name" from "wizard") select "wizard_name"."first_name" from "wizard_name" order by "first_name""#;
    let build = |db: &kiseri::Kiseri| {
        db.with_not_materialized("wizard_name", db.select_from("wizard").select("first_name"))
            .select_from("wizard_name")
            .select("wizard_name.first_name")
            .order_by("first_name")
            .compile()
    };
    test_sql_without_mysql(build, expected(sql, params![]), expected(sql, params![]));
    test_sql_mysql_error(build, refused(Clause::MaterializedCte));
}

#[test]
fn should_create_an_insert_query_with_common_table_expressions() {
    let (postgres, sqlite) = common::dialects(&lines(&[
        r#"with "gryffindors" as (select "id", "first_name" from "wizard" where "house_id" = @1)"#,
        r#"insert into "alumnus" ("first_name") select "first_name" from "gryffindors""#,
    ]));
    let build = |db: &kiseri::Kiseri| {
        db.with(
            "gryffindors",
            db.select_from("wizard")
                .and_where("house_id", "=", 1)
                .select(["id", "first_name"]),
        )
        .insert_into("alumnus")
        .columns("first_name")
        .expression(db.select_from("gryffindors").select("first_name"))
        .compile()
    };
    test_sql_without_mysql(build, expected(postgres, params![1]), expected(sqlite, params![1]));
    test_sql_mysql_error(build, refused(Clause::WithBeforeInsert));
}

#[test]
fn an_insert_with_values_takes_a_common_table_expression() {
    let build = |db: &kiseri::Kiseri| {
        db.with("one", db.select_from("wizard").select("id").limit(1))
            .insert_into("alumnus")
            .values([("first_name", "Cedric".into())])
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            r#"with "one" as (select "id" from "wizard" limit $1) insert into "alumnus" ("first_name") values ($2)"#,
            params![1, "Cedric"],
        ),
        expected(
            r#"with "one" as (select "id" from "wizard" limit ?) insert into "alumnus" ("first_name") values (?)"#,
            params![1, "Cedric"],
        ),
    );
    test_sql_mysql_error(build, refused(Clause::WithBeforeInsert));
}

#[test]
fn an_update_and_a_delete_take_a_common_table_expression() {
    test_sql(
        |db| {
            db.with(
                "left_school",
                db.select_from("alumnus").select("id").and_where("year", "<", 1990),
            )
            .update_table("wizard")
            .set("house_id", 5)
            .and_where("id", "in", db.select_from("left_school").select("id"))
            .compile()
        },
        expected(
            r#"with "left_school" as (select "id" from "alumnus" where "year" < $1) update "wizard" set "house_id" = $2 where "id" in (select "id" from "left_school")"#,
            params![1990, 5],
        ),
        expected(
            r#"with "left_school" as (select "id" from "alumnus" where "year" < ?) update "wizard" set "house_id" = ? where "id" in (select "id" from "left_school")"#,
            params![1990, 5],
        ),
    );
    test_sql(
        |db| {
            db.with("left_school", db.select_from("alumnus").select("id"))
                .delete_from("wizard")
                .and_where("id", "in", db.select_from("left_school").select("id"))
                .compile()
        },
        expected(
            r#"with "left_school" as (select "id" from "alumnus") delete from "wizard" where "id" in (select "id" from "left_school")"#,
            params![],
        ),
        expected(
            r#"with "left_school" as (select "id" from "alumnus") delete from "wizard" where "id" in (select "id" from "left_school")"#,
            params![],
        ),
    );
}

#[test]
fn a_select_without_from_takes_a_common_table_expression() {
    test_sql_postgres(
        |db| {
            db.with("n", db.select_from("wizard").select("id").limit(1))
                .select_no_from(|eb| [eb.select_from("n").select("id").as_("first")])
                .compile()
        },
        expected(
            r#"with "n" as (select "id" from "wizard" limit $1) select (select "id" from "n") as "first""#,
            params![1],
        ),
    );
}

#[test]
fn a_malformed_name_fails_compile_and_keeps_the_first_error() {
    for name in ["", "a(", "a()", "a(b", "a(b,)", "(a)", "a(b)c"] {
        test_error(
            |db| {
                db.with(name, db.select_from("wizard").select("id"))
                    .select_from("a")
                    .select_all()
                    .compile()
            },
            |error| matches!(error, Error::InvalidReference { reference } if reference == name),
        );
    }
    // The CTE error comes first, whichever builder it reaches.
    test_error(
        |db| {
            db.with("a(", db.select_from("wizard").select("id"))
                .insert_into("x.y.z")
                .values([("a", 1.into())])
                .compile()
        },
        |error| matches!(error, Error::InvalidReference { reference } if reference == "a("),
    );
}

#[test]
fn a_name_is_quoted_not_written() {
    let build = |db: &kiseri::Kiseri| {
        db.with(r#"x"; drop table "wizard"; --"#, db.select_from("wizard").select("id"))
            .select_from("wizard")
            .select_all()
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            r#"with "x""; drop table ""wizard""; --" as (select "id" from "wizard") select * from "wizard""#,
            params![],
        ),
        expected(
            r#"with "x""; drop table ""wizard""; --" as (select "id" from "wizard") select * from "wizard""#,
            params![],
        ),
    );
    test_sql_mysql(
        build,
        expected(
            "with `x\"; drop table \"wizard\"; --` as (select `id` from `wizard`) select * from `wizard`",
            params![],
        ),
    );
}
