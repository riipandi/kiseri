//! Kysely's `select.test.ts`, for SQLite and Postgres: `ported 17 / skipped 26 of 43`.
//!
//! Skipped, with the feature each waits for:
//!
//! - dynamic modules: "should select all columns using dynamic table"
//! - aliased expressions in `select` that need the `sql` template: "should select one field
//!   using a raw expression"
//! - a `from` list of tables or expressions: "should select columns from multiple tables in a
//!   from clause", "should select columns from multiple expressions in a from clause"
//! - locking clauses: "should select a row for update", "... for update of", "... for update
//!   with skip locked", "... for update of with skip locked", "... with skipLocked called before
//!   forUpdate", `should support "${sql}"`
//! - `distinct on`: "should select with distinct on", "... that uses a selection alias", "...
//!   that uses a RawBuilder expression"
//! - `modify_front` and `modify_end`: "modifyFront should add arbitrary SQL to the front of the
//!   query", "modifyEnd should add arbitrary SQL to the end of the query"
//! - `limit` and `offset` take integers only: "should create a select query with literal limit
//!   and offset", "... with limit and offset expressions", "... with limit null"
//! - `fetch` (offset-fetch paging): "should create a select query with order by, offset and
//!   fetch", "... offset and fetch only", "... offset and fetch with ties"
//! - `top`, which only MSSQL has (no SQLite or Postgres expectation): "should create a select
//!   query with top", "... top and order by", "... top percent", "... top with ties", "... top
//!   percent with ties"

#[macro_use]
mod common;

use common::{expected, test_sql, test_sql_postgres};
use kiseri::sql;

#[test]
fn should_select_all_columns() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_all()
                .and_where("first_name", "=", "Harry")
                .compile()
        },
        expected(r#"select * from "wizard" where "first_name" = $1"#, params!["Harry"]),
        expected(r#"select * from "wizard" where "first_name" = ?"#, params!["Harry"]),
    );
}

#[test]
fn should_select_all_columns_of_a_table() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_all_from("wizard")
                .and_where("first_name", "=", "Harry")
                .compile()
        },
        expected(r#"select "wizard".* from "wizard" where "first_name" = $1"#, params!["Harry"]),
        expected(r#"select "wizard".* from "wizard" where "first_name" = ?"#, params!["Harry"]),
    );
}

// Kysely runs this on Postgres only.
#[test]
fn should_select_all_columns_of_a_table_with_a_schema() {
    test_sql_postgres(
        |db| {
            db.select_from("gringotts.artifact")
                .select_all_from("gringotts.artifact")
                .compile()
        },
        expected(r#"select "gringotts"."artifact".* from "gringotts"."artifact""#, params![]),
    );
}

#[test]
fn should_select_one_column() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select("last_name")
                .and_where("first_name", "=", "Hermione")
                .compile()
        },
        expected(
            r#"select "last_name" from "wizard" where "first_name" = $1"#,
            params!["Hermione"],
        ),
        expected(
            r#"select "last_name" from "wizard" where "first_name" = ?"#,
            params!["Hermione"],
        ),
    );
}

#[test]
fn should_select_one_column_with_an_alias() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select("last_name as ln")
                .and_where("first_name", "=", "Hermione")
                .compile()
        },
        expected(
            r#"select "last_name" as "ln" from "wizard" where "first_name" = $1"#,
            params!["Hermione"],
        ),
        expected(
            r#"select "last_name" as "ln" from "wizard" where "first_name" = ?"#,
            params!["Hermione"],
        ),
    );
}

#[test]
fn should_select_one_column_with_a_table_name() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select("wizard.last_name")
                .and_where("first_name", "=", "Hermione")
                .compile()
        },
        expected(
            r#"select "wizard"."last_name" from "wizard" where "first_name" = $1"#,
            params!["Hermione"],
        ),
        expected(
            r#"select "wizard"."last_name" from "wizard" where "first_name" = ?"#,
            params!["Hermione"],
        ),
    );
}

#[test]
fn should_select_one_column_with_a_table_name_and_an_alias() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select("wizard.last_name as ln")
                .and_where("first_name", "=", "Hermione")
                .compile()
        },
        expected(
            r#"select "wizard"."last_name" as "ln" from "wizard" where "first_name" = $1"#,
            params!["Hermione"],
        ),
        expected(
            r#"select "wizard"."last_name" as "ln" from "wizard" where "first_name" = ?"#,
            params!["Hermione"],
        ),
    );
}

#[test]
fn should_select_columns_from_joined_tables() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .inner_join("spell", "wizard_id", "wizard.id")
                .inner_join("artifact", "spell_id", "spell.id")
                .and_where("first_name", "=", "Hermione")
                .select([
                    "first_name",
                    "spell.name as spell_name",
                    "artifact.name as artifact_name",
                ])
                .compile()
        },
        expected(
            concat!(
                r#"select "first_name", "spell"."name" as "spell_name", "artifact"."name" as "artifact_name" "#,
                r#"from "wizard" inner join "spell" on "wizard_id" = "wizard"."id" "#,
                r#"inner join "artifact" on "spell_id" = "spell"."id" where "first_name" = $1"#,
            ),
            params!["Hermione"],
        ),
        expected(
            concat!(
                r#"select "first_name", "spell"."name" as "spell_name", "artifact"."name" as "artifact_name" "#,
                r#"from "wizard" inner join "spell" on "wizard_id" = "wizard"."id" "#,
                r#"inner join "artifact" on "spell_id" = "spell"."id" where "first_name" = ?"#,
            ),
            params!["Hermione"],
        ),
    );
}

#[test]
fn should_select_with_distinct() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select("house_id")
                .distinct()
                .order_by("house_id")
                .compile()
        },
        expected(r#"select distinct "house_id" from "wizard" order by "house_id""#, params![]),
        expected(r#"select distinct "house_id" from "wizard" order by "house_id""#, params![]),
    );
}

#[test]
fn should_create_a_select_query_with_limit_and_offset() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select("first_name")
                .limit(2)
                .offset(1)
                .compile()
        },
        expected(r#"select "first_name" from "wizard" limit $1 offset $2"#, params![2, 1]),
        expected(r#"select "first_name" from "wizard" limit ? offset ?"#, params![2, 1]),
    );
}

#[test]
fn should_select_one_field_using_a_subquery() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [eb.select_from("spell")
                        .and_where_ref("wizard.id", "=", "spell.wizard_id")
                        .select("name")
                        .as_("spell_name")]
                })
                .and_where("first_name", "=", "Hermione")
                .compile()
        },
        expected(
            r#"select (select "name" from "spell" where "wizard"."id" = "spell"."wizard_id") as "spell_name" from "wizard" where "first_name" = $1"#,
            params!["Hermione"],
        ),
        expected(
            r#"select (select "name" from "spell" where "wizard"."id" = "spell"."wizard_id") as "spell_name" from "wizard" where "first_name" = ?"#,
            params!["Hermione"],
        ),
    );
}

// Kysely mixes strings, raw SQL, and a subquery in one array; here they are one call each, and
// the selections keep the order of the calls.
#[test]
fn should_select_multiple_fields() {
    let build = |db: &kiseri::Kiseri| {
        db.select_from("wizard")
            .select([
                "first_name",
                "last_name as ln",
                "wizard.house_id",
                "wizard.first_name as fn",
            ])
            .select_expr(|eb| {
                [
                    sql::raw("first_name || ' ' || last_name").as_("full_name"),
                    eb.select_from("spell")
                        .and_where_ref("wizard.id", "=", "wizard_id")
                        .select("name")
                        .as_("spell_name"),
                ]
            })
            .and_where("first_name", "=", "Hermione")
            .compile()
    };
    test_sql(
        build,
        expected(
            concat!(
                r#"select "first_name", "last_name" as "ln", "wizard"."house_id", "wizard"."first_name" as "fn", "#,
                r#"first_name || ' ' || last_name as "full_name", "#,
                r#"(select "name" from "spell" where "wizard"."id" = "wizard_id") as "spell_name" "#,
                r#"from "wizard" where "first_name" = $1"#,
            ),
            params!["Hermione"],
        ),
        expected(
            concat!(
                r#"select "first_name", "last_name" as "ln", "wizard"."house_id", "wizard"."first_name" as "fn", "#,
                r#"first_name || ' ' || last_name as "full_name", "#,
                r#"(select "name" from "spell" where "wizard"."id" = "wizard_id") as "spell_name" "#,
                r#"from "wizard" where "first_name" = ?"#,
            ),
            params!["Hermione"],
        ),
    );
}

#[test]
fn should_use_a_cast_in_a_select_call() {
    test_sql(
        |db| {
            db.select_from("artifact")
                .select_expr(|eb| [eb.cast("price", "double precision").as_("price")])
                .compile()
        },
        expected(
            r#"select cast("price" as double precision) as "price" from "artifact""#,
            params![],
        ),
        expected(
            r#"select cast("price" as double precision) as "price" from "artifact""#,
            params![],
        ),
    );
}

#[test]
fn should_create_a_select_statement_without_a_from_clause() {
    test_sql(
        |db| {
            db.select_no_from(|eb| {
                [eb.select_from("wizard")
                    .select("first_name")
                    .order_by("first_name")
                    .limit(1)
                    .as_("wizard_first_name")]
            })
            .compile()
        },
        expected(
            r#"select (select "first_name" from "wizard" order by "first_name" limit $1) as "wizard_first_name""#,
            params![1],
        ),
        expected(
            r#"select (select "first_name" from "wizard" order by "first_name" limit ?) as "wizard_first_name""#,
            params![1],
        ),
    );
}

#[test]
fn should_select_the_count_of_hermiones_using_count() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [eb.fn_()
                        .count(eb.case().when("first_name", "=", "Hermione").then(1).end())
                        .as_("num_hermiones")]
                })
                .compile()
        },
        expected(
            r#"select count(case when "first_name" = $1 then 1 end) as "num_hermiones" from "wizard""#,
            params!["Hermione"],
        ),
        expected(
            r#"select count(case when "first_name" = ? then 1 end) as "num_hermiones" from "wizard""#,
            params!["Hermione"],
        ),
    );
}

#[test]
fn should_select_the_count_of_hermiones_using_sum() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [eb.fn_()
                        .sum(eb.case().when("first_name", "=", "Hermione").then(1).else_(0).end())
                        .as_("num_hermiones")]
                })
                .compile()
        },
        expected(
            r#"select sum(case when "first_name" = $1 then 1 else 0 end) as "num_hermiones" from "wizard""#,
            params!["Hermione"],
        ),
        expected(
            r#"select sum(case when "first_name" = ? then 1 else 0 end) as "num_hermiones" from "wizard""#,
            params!["Hermione"],
        ),
    );
}

#[test]
fn should_use_an_aggregate_function_in_a_select_call() {
    let text = r#"select max("wizard"."first_name") as "max_first_name", min("wizard"."first_name") as "min_first_name" from "wizard""#;
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_expr(|_| {
                    [
                        db.fn_().max("wizard.first_name").as_("max_first_name"),
                        db.fn_().min("wizard.first_name").as_("min_first_name"),
                    ]
                })
                .compile()
        },
        expected(text, params![]),
        expected(text, params![]),
    );
}
