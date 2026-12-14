//! Kysely's `select.test.ts`, for SQLite and Postgres: `ported 10 / skipped 33 of 43`.
//!
//! Skipped, with the feature each waits for:
//!
//! - dynamic modules: "should select all columns using dynamic table"
//! - aliased expressions in `select` (subqueries, raw SQL, functions, `case`, `cast`):
//!   "should select one field using a subquery", "should select the count of jennifers using
//!   count", "... using sum", "should select one field using a raw expression", "should select
//!   multiple fields", "should use an aggregate function in a select call", "should use a cast in
//!   a select call"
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
//! - `select_no_from`: "should create a select statement without a `from` clause"
//! - `fetch` (offset-fetch paging): "should create a select query with order by, offset and
//!   fetch", "... offset and fetch only", "... offset and fetch with ties"
//! - `top`, which only MSSQL has (no SQLite or Postgres expectation): "should create a select
//!   query with top", "... top and order by", "... top percent", "... top with ties", "... top
//!   percent with ties"

#[macro_use]
mod common;

use common::{expected, test_sql, test_sql_postgres};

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
