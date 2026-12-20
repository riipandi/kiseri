//! SQLite's own error text. Query execution, values, row decoding, and error kinds run on every
//! driver in `conformance.rs`.

#![cfg(feature = "driver")]

mod common;

use kiseri::{Error, JsonOp, sql};
use kiseri_sqlite::helpers::{json_array_from, json_build_object, json_object_from};

use common::{block_on, run, seeded};

#[test]
fn error_messages_are_sqlites_own() {
    let (_driver, db) = seeded();

    // SQLite rejects `offset` without `limit`; Postgres accepts it.
    let error = block_on(db.select_from("wizard").select_all().offset(1).execute()).unwrap_err();
    assert!(error.to_string().contains("syntax error"), "{error}");

    let error = block_on(db.select_from("owl").select_all().execute()).unwrap_err();
    assert!(error.to_string().contains("no such table"), "{error}");

    let error = block_on(
        db.insert_into("wizard")
            .values([
                ("first_name", "Harry".into()),
                ("last_name", "Potter".into()),
                ("house_id", 1.into()),
                ("year", 5.into()),
            ])
            .execute_result(),
    )
    .unwrap_err();
    let Error::Database(database) = &error else {
        panic!("{error:?}")
    };
    assert!(
        database.message().contains("UNIQUE constraint failed"),
        "{}",
        database.message()
    );
}

#[test]
fn an_aggregate_orders_and_filters_its_arguments() {
    let (_driver, db) = seeded();

    let row = block_on(
        db.select_from("wizard")
            .select_expr(|eb| {
                [eb.fn_()
                    .agg("group_concat", ("first_name", kiseri::sql::raw("','")))
                    .order_by(("first_name", "desc"))
                    .filter_where("house_id", "=", 1)
                    .as_("names")]
            })
            .execute_take_first_or_throw(),
    )
    .unwrap();
    assert_eq!(row.get::<String>("names").unwrap(), "Hermione,Harry,Albus");
}

#[test]
fn within_group_and_a_table_wildcard_are_refused_before_the_database_sees_them() {
    let (_driver, db) = seeded();

    let error = block_on(
        db.select_from("wizard")
            .select_expr(|eb| [eb.fn_().count_all_from("wizard").as_("n")])
            .execute(),
    )
    .unwrap_err();
    assert!(matches!(error, Error::UnsupportedClause { dialect: "SQLite", .. }), "{error:?}");
}

#[test]
fn intersect_all_except_all_and_parenthesized_operands_are_refused_before_the_database_sees_them() {
    let (_driver, db) = seeded();

    let operand = || db.select_from("house").select("id");
    let errors = [
        block_on(db.select_from("wizard").select("id").intersect_all(operand()).execute()),
        block_on(db.select_from("wizard").select("id").except_all(operand()).execute()),
        block_on(
            db.select_from("wizard")
                .select("id")
                .union(|eb: &kiseri::ExpressionBuilder| eb.parens(eb.select_from("house").select("id")))
                .execute(),
        ),
    ];
    for result in errors {
        let error = result.unwrap_err();
        assert!(matches!(error, Error::UnsupportedClause { dialect: "SQLite", .. }), "{error:?}");
    }
}

#[test]
fn insert_or_actions_and_replace_into_run() {
    let (_driver, db) = seeded();

    let result = block_on(
        db.insert_into("house")
            .values([("name", "Gryffindor".into()), ("founder", "Godric".into())])
            .or_ignore()
            .execute_result(),
    )
    .unwrap();
    assert_eq!(result.num_inserted_or_updated_rows, Some(0));

    block_on(
        db.insert_into("house")
            .values([
                ("id", 1.into()),
                ("name", "Gryffindor".into()),
                ("founder", "Godric".into()),
            ])
            .or_replace()
            .execute(),
    )
    .unwrap();
    block_on(
        db.replace_into("house")
            .values([
                ("id", 4.into()),
                ("name", "Ravenclaw".into()),
                ("founder", "Rowena".into()),
            ])
            .execute(),
    )
    .unwrap();
    let rows = block_on(
        db.select_from("house")
            .select("founder")
            .and_where("id", "in", [1, 4])
            .order_by("id")
            .execute(),
    )
    .unwrap();
    let founders: Vec<String> = rows.iter().map(|row| row.get("founder").unwrap()).collect();
    assert_eq!(founders, ["Godric", "Rowena"]);

    let error = block_on(
        db.insert_into("house")
            .values([("name", "Gryffindor".into())])
            .or_abort()
            .execute(),
    )
    .unwrap_err();
    assert!(matches!(error, Error::Database(_)), "{error:?}");
}

#[test]
fn distinct_on_row_locks_and_on_constraint_are_refused_before_the_database_sees_them() {
    let (_driver, db) = seeded();

    let results = [
        block_on(
            db.select_from("wizard")
                .select("id")
                .distinct_on(["house_id"])
                .execute(),
        ),
        block_on(db.select_from("wizard").select("id").for_update().execute()),
        block_on(db.select_from("wizard").select("id").skip_locked().execute()),
        block_on(
            db.insert_into("house")
                .values([("name", "Gryffindor".into())])
                .on_conflict(|oc| oc.constraint("house_name_key").do_nothing())
                .execute(),
        ),
    ];
    for result in results {
        let error = result.unwrap_err();
        assert!(matches!(error, Error::UnsupportedClause { dialect: "SQLite", .. }), "{error:?}");
    }
}

#[test]
fn json_helpers_read_children_as_nested_json() {
    let (_driver, db) = seeded();

    let wizards = json_array_from(
        db.select_from("wizard")
            .select(["first_name", "year"])
            .and_where_ref("wizard.house_id", "=", "house.id")
            .order_by("wizard.id"),
    )
    .unwrap();
    let nobody = json_array_from(
        db.select_from("wizard")
            .select("first_name")
            .and_where_ref("wizard.house_id", "=", "house.id")
            .and_where("wizard.year", ">", 100),
    )
    .unwrap();
    let founder = json_object_from(
        db.select_from("wizard")
            .select_expr(|eb| [eb.ref_("first_name").as_("name")])
            .and_where_ref("wizard.house_id", "=", "house.id")
            .order_by("wizard.id")
            .limit(1),
    )
    .unwrap();
    let card = json_build_object([
        ("house", sql::ref_("house.name")),
        ("founder", sql::ref_("house.founder")),
    ]);
    let row = block_on(
        db.select_from("house")
            .select_expr(|_| {
                [
                    wizards.as_("wizards"),
                    nobody.as_("nobody"),
                    founder.as_("first_wizard"),
                    card.as_("card"),
                ]
            })
            .and_where("house.id", "=", 1)
            .execute_take_first_or_throw(),
    )
    .unwrap();

    let json = |column: &str| serde_json::from_str::<serde_json::Value>(&row.get::<String>(column).unwrap()).unwrap();
    assert_eq!(
        json("wizards"),
        serde_json::json!([
            {"first_name": "Harry", "year": 5},
            {"first_name": "Hermione", "year": 5},
            {"first_name": "Albus", "year": null},
        ])
    );
    assert_eq!(json("nobody"), serde_json::json!([]));
    assert_eq!(json("first_wizard"), serde_json::json!({"name": "Harry"}));
    assert_eq!(
        json("card"),
        serde_json::json!({"house": "Gryffindor", "founder": "Godric Gryffindor"})
    );
}

/// The helpers return text on SQLite; the plugin reads it as nested values, and `CamelCase`
/// then renames the keys inside.
#[cfg(feature = "json")]
#[test]
fn parse_json_results_reads_the_helper_text_as_json() {
    use kiseri::Value;
    use kiseri::plugin::{CamelCase, ParseJsonResults};

    let (_driver, db) = seeded();
    let wizards = json_array_from(
        db.select_from("wizard")
            .select(["first_name", "house_id"])
            .and_where_ref("wizard.house_id", "=", "house.id")
            .order_by("wizard.id")
            .limit(2),
    )
    .unwrap();
    let query = |db: &kiseri::Kiseri| {
        let query = db
            .select_from("house")
            .select_expr(|_| [wizards.clone().as_("wizardList")])
            .and_where("house.id", "=", 1);
        async move { query.execute_take_first_or_throw().await }
    };

    let text = block_on(query(&db)).unwrap();
    assert!(matches!(text.get::<Value>("wizardList").unwrap(), Value::Text(_)));

    let db = db.with_plugin(ParseJsonResults::new()).with_plugin(CamelCase::new());
    let parsed = block_on(query(&db)).unwrap();
    assert_eq!(
        parsed.get::<Value>("wizardList").unwrap(),
        Value::Json(serde_json::json!([
            {"firstName": "Harry", "houseId": 1},
            {"firstName": "Hermione", "houseId": 1},
        ]))
    );
}

#[test]
fn a_json_column_is_traversed_by_operators_and_by_path() {
    let (driver, db) = seeded();
    block_on(run(&driver, &["create table potion (id integer primary key, doc text)"])).unwrap();
    block_on(
        db.insert_into("potion")
            .values([
                ("id", 1.into()),
                (
                    "doc",
                    r#"{"owner": {"name": "Harry", "wands": ["holly", "elder"], "it's": "a \\ quote\""}}"#.into(),
                ),
            ])
            .execute(),
    )
    .unwrap();

    let row = block_on(
        db.select_from("potion")
            .select_expr(|eb| {
                [
                    eb.ref_json("doc", JsonOp::ArrowText)
                        .key("owner")
                        .key("name")
                        .as_("chain_name"),
                    eb.ref_json("doc", JsonOp::ArrowText)
                        .key("owner")
                        .key("wands")
                        .at(1)
                        .as_("chain_wand"),
                    eb.ref_json("doc", JsonOp::ArrowTextPath)
                        .key("owner")
                        .key("name")
                        .as_("path_name"),
                    eb.ref_json("doc", JsonOp::ArrowTextPath)
                        .key("owner")
                        .key("wands")
                        .at(0)
                        .as_("path_wand"),
                    eb.ref_json("doc", JsonOp::ArrowTextPath)
                        .key("owner")
                        .key("wands")
                        .at_from_end(1)
                        .as_("path_last_wand"),
                    eb.ref_json("doc", JsonOp::ArrowTextPath)
                        .key("owner")
                        .key("it's")
                        .as_("path_quote"),
                    eb.ref_json("doc", JsonOp::Arrow)
                        .key("owner")
                        .key("wands")
                        .as_("chain_json"),
                ]
            })
            .and_where_expr(|eb| eb.cmp(eb.ref_json("doc", JsonOp::ArrowText).key("owner").key("name"), "=", "Harry"))
            .execute_take_first_or_throw(),
    )
    .unwrap();
    assert_eq!(row.get::<String>("chain_name").unwrap(), "Harry");
    assert_eq!(row.get::<String>("chain_wand").unwrap(), "elder");
    assert_eq!(row.get::<String>("path_name").unwrap(), "Harry");
    assert_eq!(row.get::<String>("path_wand").unwrap(), "holly");
    assert_eq!(row.get::<String>("path_last_wand").unwrap(), "elder");
    assert_eq!(row.get::<String>("path_quote").unwrap(), "a \\ quote\"");
    assert_eq!(row.get::<String>("chain_json").unwrap(), r#"["holly","elder"]"#);

    // A member with every character that matters finds nothing, and breaks nothing.
    let rows = block_on(
        db.select_from("potion")
            .select_expr(|eb| [eb.ref_json("doc", JsonOp::ArrowTextPath).key(r#"a"b'c\d"#).as_("x")])
            .execute(),
    )
    .unwrap();
    assert_eq!(rows[0].get::<Option<String>>("x").unwrap(), None);
}

#[test]
fn update_and_delete_take_no_order_by_or_limit() {
    // The refusal in the SQLite compiler follows this: the bundled library is built without
    // `SQLITE_ENABLE_UPDATE_DELETE_LIMIT`.
    let (driver, _db) = seeded();
    for statement in [
        "update wizard set year = 2 order by id limit 1",
        "update wizard set year = 2 limit 1",
        "delete from wizard order by id limit 1",
        "delete from wizard limit 1",
    ] {
        let error = block_on(run(&driver, &[statement])).unwrap_err();
        assert!(error.to_string().contains("syntax error"), "{statement}: {error}");
    }
}
