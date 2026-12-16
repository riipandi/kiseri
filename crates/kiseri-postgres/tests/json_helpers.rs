//! The SQL of the Postgres JSON helpers; `postgres.rs` runs them.

use kiseri::{Kiseri, sql};
use kiseri_postgres::PostgresDialect;
use kiseri_postgres::helpers::{json_array_from, json_build_object, json_object_from};

fn db() -> Kiseri {
    Kiseri::new(PostgresDialect::compile_only())
}

#[test]
fn an_array_wraps_the_subquery() {
    let db = db();
    let wizards =
        db.select_from("wizard")
            .select(["id", "first_name"])
            .and_where_ref("wizard.house_id", "=", "house.id");
    let query = db
        .select_from("house")
        .select("name")
        .select_expr(|_| [json_array_from(wizards).as_("wizards")])
        .compile()
        .unwrap();
    assert_eq!(
        query.sql,
        concat!(
            r#"select "name", (select coalesce(json_agg(agg), '[]') from "#,
            r#"(select "id", "first_name" from "wizard" where "wizard"."house_id" = "house"."id") as agg) "#,
            r#"as "wizards" from "house""#,
        )
    );
    assert!(query.parameters.is_empty());
}

#[test]
fn an_object_wraps_the_subquery_and_even_select_all_works() {
    let db = db();
    let query = db
        .select_from("wizard")
        .select_expr(|_| [json_object_from(db.select_from("house").select_all().limit(1)).as_("house")])
        .compile()
        .unwrap();
    assert_eq!(
        query.sql,
        concat!(
            r#"select (select to_json(obj) from (select * from "house" limit $1) as obj) "#,
            r#"as "house" from "wizard""#,
        )
    );
}

#[test]
fn a_key_is_bound_as_text() {
    let db = db();
    let query = db
        .select_from("wizard")
        .select_expr(|_| {
            [json_build_object([("it's", sql::ref_("first_name")), ("year", sql::ref_("wizard.year"))]).as_("o")]
        })
        .compile()
        .unwrap();
    assert_eq!(
        query.sql,
        concat!(
            r#"select json_build_object(cast($1 as text), "first_name", cast($2 as text), "wizard"."year") "#,
            r#"as "o" from "wizard""#,
        )
    );
    assert_eq!(query.parameters, [kiseri::Value::from("it's"), kiseri::Value::from("year")]);
}
