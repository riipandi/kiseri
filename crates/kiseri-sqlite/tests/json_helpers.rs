//! The SQL of the SQLite JSON helpers; `execute.rs` runs them.

use kiseri::{Error, Kiseri, sql};
use kiseri_sqlite::SqliteDialect;
use kiseri_sqlite::helpers::{json_array_from, json_build_object, json_object_from};

fn db() -> Kiseri {
    Kiseri::new(SqliteDialect::compile_only())
}

#[test]
fn an_array_is_built_from_the_named_selections() {
    let db = db();
    let wizards = db
        .select_from("wizard")
        .select(["wizard.id", "first_name"])
        .select_expr(|eb| [eb.ref_("year").as_("school_year")])
        .and_where_ref("wizard.house_id", "=", "house.id");
    let array = json_array_from(wizards).unwrap();
    let query = db
        .select_from("house")
        .select("name")
        .select_expr(|_| [array.as_("wizards")])
        .compile()
        .unwrap();
    assert_eq!(
        query.sql,
        concat!(
            r#"select "name", (select coalesce(json_group_array(json_object("#,
            r#"?, "agg"."id", ?, "agg"."first_name", ?, "agg"."school_year")), '[]') from "#,
            r#"(select "wizard"."id", "first_name", "year" as "school_year" from "wizard" "#,
            r#"where "wizard"."house_id" = "house"."id") as agg) as "wizards" from "house""#,
        )
    );
    assert_eq!(
        query.parameters,
        [
            kiseri::Value::from("id"),
            kiseri::Value::from("first_name"),
            kiseri::Value::from("school_year"),
        ]
    );
}

#[test]
fn an_object_is_built_from_the_named_selections() {
    let db = db();
    let house = json_object_from(db.select_from("house").select("name").limit(1)).unwrap();
    let query = db
        .select_from("wizard")
        .select_expr(|_| [house.as_("house")])
        .compile()
        .unwrap();
    assert_eq!(
        query.sql,
        concat!(
            r#"select (select json_object(?, "obj"."name") from "#,
            r#"(select "name" from "house" limit ?) as obj) as "house" from "wizard""#,
        )
    );
}

#[test]
fn a_key_is_bound_not_written() {
    let db = db();
    let object = json_build_object([("it's", sql::ref_("first_name")), ("year", sql::ref_("wizard.year"))]);
    let query = db
        .select_from("wizard")
        .select_expr(|_| [object.as_("o")])
        .compile()
        .unwrap();
    assert_eq!(
        query.sql,
        r#"select json_object(?, "first_name", ?, "wizard"."year") as "o" from "wizard""#
    );
    assert_eq!(query.parameters, [kiseri::Value::from("it's"), kiseri::Value::from("year")]);
}

#[test]
fn a_selection_without_a_name_is_refused() {
    let db = db();
    for query in [
        db.select_from("wizard").select_all(),
        db.select_from("wizard").select("wizard.*"),
        db.select_from("wizard")
            .select_expr(|eb| [eb.lit(1).as_("one")])
            .select_all(),
    ] {
        assert!(matches!(json_array_from(query.clone()), Err(Error::InvalidReference { .. })));
        assert!(matches!(json_object_from(query), Err(Error::InvalidReference { .. })));
    }
}
