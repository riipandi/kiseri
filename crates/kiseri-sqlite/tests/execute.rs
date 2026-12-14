//! Every builder run against an in-memory SQLite database.

#![cfg(feature = "driver")]

mod common;

use kiseri::{DatabaseErrorKind, Error, FromRow, Value};
use kiseri::{Kiseri, Row};

use common::{block_on, seeded};

#[derive(Debug, PartialEq, FromRow)]
struct Wizard {
    first_name: String,
    last_name: String,
    year: Option<i32>,
}

fn names(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .map(|row| row.get::<String>("first_name").unwrap())
        .collect()
}

fn kind_of(error: &Error) -> Option<DatabaseErrorKind> {
    match error {
        Error::Database(error) => Some(error.kind()),
        _ => None,
    }
}

#[test]
fn select_with_join_where_order_and_limit() {
    let (_driver, db) = seeded();
    let rows = block_on(
        db.select_from("wizard as w")
            .inner_join("house as h", "h.id", "w.house_id")
            .select(["w.first_name", "h.name as house"])
            .where_("h.name", "=", "Gryffindor")
            .where_("w.year", ">=", 5)
            .order_by("w.first_name")
            .limit(10)
            .execute(),
    )
    .unwrap();
    assert_eq!(names(&rows), ["Harry", "Hermione"]);
    assert_eq!(rows[0].columns(), ["first_name", "house"]);
    assert_eq!(rows[0].get::<String>("house").unwrap(), "Gryffindor");
}

#[test]
fn select_group_by_having_distinct_offset_and_in_list() {
    let (_driver, db) = seeded();
    let rows = block_on(
        db.select_from("wizard")
            .select(["house_id"])
            .group_by("house_id")
            .having("house_id", ">", 1)
            .order_by("house_id")
            .limit(10)
            .offset(1)
            .execute(),
    )
    .unwrap();
    assert_eq!(rows.iter().map(|row| row.get::<i64>(0).unwrap()).collect::<Vec<_>>(), [3, 4]);

    let rows = block_on(
        db.select_from("wizard")
            .distinct()
            .select(["year"])
            .where_("first_name", "in", ["Harry", "Hermione", "Draco"])
            .order_by("year")
            .execute(),
    )
    .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get::<i32>("year").unwrap(), 5);
}

#[test]
fn nulls_and_text_decode_by_storage_class() {
    let (_driver, db) = seeded();
    let row = block_on(
        db.select_from("wizard")
            .select(["first_name", "year"])
            .where_("first_name", "=", "Albus")
            .execute_take_first_or_throw(),
    )
    .unwrap();
    assert_eq!(row.get::<Option<i32>>("year").unwrap(), None);
    assert_eq!(row.values()[1], Value::Null);
    assert_eq!(row.values()[0], Value::Text("Albus".into()));
}

#[test]
fn a_null_condition_matches_null_rows() {
    let (_driver, db) = seeded();
    let rows = block_on(
        db.select_from("wizard")
            .select(["first_name"])
            .where_("year", "=", None::<i32>)
            .execute(),
    )
    .unwrap();
    assert_eq!(names(&rows), ["Albus"]);
}

#[test]
fn take_first_variants() {
    let (_driver, db) = seeded();
    let missing = || {
        db.select_from("wizard")
            .select_all()
            .where_("first_name", "=", "Voldemort")
    };
    assert!(block_on(missing().execute_take_first()).unwrap().is_none());
    assert!(matches!(
        block_on(missing().execute_take_first_or_throw()),
        Err(Error::NoResult)
    ));
    let first = block_on(
        db.select_from("spell")
            .select_all()
            .order_by("name")
            .execute_take_first(),
    )
    .unwrap()
    .unwrap();
    assert_eq!(first.get::<String>("name").unwrap(), "Disarming Charm");
}

#[test]
fn insert_reports_the_row_id_and_count() {
    let (_driver, db) = seeded();
    let result = block_on(
        db.insert_into("wizard")
            .values([
                ("first_name", "Neville".into()),
                ("last_name", "Longbottom".into()),
                ("house_id", 1.into()),
                ("year", 5.into()),
            ])
            .execute_result(),
    )
    .unwrap();
    assert_eq!(result.insert_id, Some(7));
    assert_eq!(result.num_inserted_or_updated_rows, Some(1));

    let result = block_on(
        db.insert_into("spell")
            .values([
                [("name", "Stunning Spell".into()), ("incantation", "Stupefy".into())],
                [("name", "Summoning Charm".into()), ("incantation", "Accio".into())],
            ])
            .execute_result(),
    )
    .unwrap();
    assert_eq!(result.insert_id, Some(5));
    assert_eq!(result.num_inserted_or_updated_rows, Some(2));
}

#[test]
fn insert_with_returning_returns_rows() {
    let (_driver, db) = seeded();
    let row = block_on(
        db.insert_into("house")
            .values([("name", "Durmstrang".into())])
            .returning(["id", "name"])
            .execute_take_first_or_throw(),
    )
    .unwrap();
    assert_eq!(row.get::<i64>("id").unwrap(), 5);
    assert_eq!(row.get::<String>("name").unwrap(), "Durmstrang");
}

#[test]
fn update_and_delete_report_their_counts() {
    let (_driver, db) = seeded();
    let updated = block_on(
        db.update_table("wizard")
            .set("year", 6)
            .where_("house_id", "=", 1)
            .execute_result(),
    )
    .unwrap();
    assert_eq!(updated.num_updated_rows, 3);

    let rows = block_on(
        db.update_table("wizard")
            .set("year", 7)
            .where_("first_name", "=", "Luna")
            .returning(["first_name", "year"])
            .execute(),
    )
    .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get::<i32>("year").unwrap(), 7);

    let deleted = block_on(db.delete_from("wizard").where_("house_id", "=", 1).execute_result()).unwrap();
    assert_eq!(deleted.num_deleted_rows, 3);
    let none = block_on(db.delete_from("wizard").where_("house_id", "=", 1).execute_result()).unwrap();
    assert_eq!(none.num_deleted_rows, 0);
}

#[test]
fn derive_from_row_through_execute_as() {
    let (_driver, db) = seeded();
    let wizards = block_on(
        db.select_from("wizard")
            .select(["first_name", "last_name", "year"])
            .where_("house_id", "=", 1)
            .order_by("first_name")
            .execute_as::<Wizard>(),
    )
    .unwrap();
    assert_eq!(
        wizards,
        [
            Wizard {
                first_name: "Albus".into(),
                last_name: "Dumbledore".into(),
                year: None
            },
            Wizard {
                first_name: "Harry".into(),
                last_name: "Potter".into(),
                year: Some(5)
            },
            Wizard {
                first_name: "Hermione".into(),
                last_name: "Granger".into(),
                year: Some(5)
            },
        ]
    );
    let luna = block_on(
        db.select_from("wizard")
            .select(["first_name", "last_name", "year"])
            .where_("first_name", "=", "Luna")
            .execute_take_first_or_throw_as::<Wizard>(),
    )
    .unwrap();
    assert_eq!(luna.last_name, "Lovegood");
    let nobody = block_on(
        db.select_from("wizard")
            .select(["first_name", "last_name", "year"])
            .where_("first_name", "=", "Voldemort")
            .execute_take_first_as::<Wizard>(),
    )
    .unwrap();
    assert_eq!(nobody, None);
}

#[test]
fn a_syntax_error_is_a_database_error_of_kind_other() {
    let (_driver, db) = seeded();
    // SQLite rejects `offset` without `limit`.
    let error = block_on(db.select_from("wizard").select_all().offset(1).execute()).unwrap_err();
    assert_eq!(kind_of(&error), Some(DatabaseErrorKind::Other));
    assert!(error.to_string().contains("syntax error"), "{error}");
}

#[test]
fn a_missing_table_is_a_database_error_of_kind_other() {
    let (_driver, db) = seeded();
    let error = block_on(db.select_from("owl").select_all().execute()).unwrap_err();
    assert_eq!(kind_of(&error), Some(DatabaseErrorKind::Other));
    assert!(error.to_string().contains("no such table"), "{error}");
}

fn insert_wizard(db: &Kiseri, first: &str, last: &str, house_id: Value, year: Value) -> Result<(), Error> {
    block_on(
        db.insert_into("wizard")
            .values([
                ("first_name", first.into()),
                ("last_name", last.into()),
                ("house_id", house_id),
                ("year", year),
            ])
            .execute_result(),
    )
    .map(|_| ())
}

#[test]
fn unique_violation_maps_to_unique_violation() {
    let (_driver, db) = seeded();
    let error = insert_wizard(&db, "Harry", "Potter", 1.into(), 5.into()).unwrap_err();
    assert_eq!(kind_of(&error), Some(DatabaseErrorKind::UniqueViolation));
    let Error::Database(database) = &error else {
        unreachable!()
    };
    assert_eq!(database.code(), Some("2067"));
    assert_eq!(database.table(), Some("wizard"));
    assert!(
        database.message().contains("UNIQUE constraint failed"),
        "{}",
        database.message()
    );

    // The connection is usable after a failed statement.
    assert!(insert_wizard(&db, "Neville", "Longbottom", 1.into(), 5.into()).is_ok());
}

#[test]
fn primary_key_violation_maps_to_unique_violation() {
    let (_driver, db) = seeded();
    let error = block_on(
        db.insert_into("house")
            .values([("id", 1.into()), ("name", "Beauxbatons".into())])
            .execute_result(),
    )
    .unwrap_err();
    assert_eq!(kind_of(&error), Some(DatabaseErrorKind::UniqueViolation));
    let Error::Database(database) = &error else {
        unreachable!()
    };
    assert_eq!(database.code(), Some("1555"));
}

#[test]
fn foreign_key_violation_maps_to_foreign_key_violation() {
    let (_driver, db) = seeded();
    let error = insert_wizard(&db, "Newt", "Scamander", 99.into(), 5.into()).unwrap_err();
    assert_eq!(kind_of(&error), Some(DatabaseErrorKind::ForeignKeyViolation));
}

#[test]
fn not_null_violation_maps_to_not_null_violation() {
    let (_driver, db) = seeded();
    let error = block_on(db.insert_into("house").values([("name", Value::Null)]).execute_result()).unwrap_err();
    assert_eq!(kind_of(&error), Some(DatabaseErrorKind::NotNullViolation));
    let Error::Database(database) = &error else {
        unreachable!()
    };
    assert_eq!(database.table(), Some("house"));
}

#[test]
fn check_violation_maps_to_check_violation() {
    let (_driver, db) = seeded();
    let error = insert_wizard(&db, "Newt", "Scamander", 1.into(), 0.into()).unwrap_err();
    assert_eq!(kind_of(&error), Some(DatabaseErrorKind::CheckViolation));
}

#[test]
fn decode_errors_name_the_column() {
    let (_driver, db) = seeded();
    let row = block_on(
        db.select_from("wizard")
            .select(["first_name"])
            .where_("first_name", "=", "Harry")
            .execute_take_first_or_throw(),
    )
    .unwrap();
    assert!(matches!(row.get::<i32>("first_name"), Err(Error::Decode { column, .. }) if column == "first_name"));
}

#[test]
fn a_second_statement_in_one_query_is_rejected() {
    let (driver, db) = seeded();
    let error = block_on(common::run(&driver, &["select 1; drop table spell"])).unwrap_err();
    assert!(matches!(error, Error::Driver(_)), "{error:?}");
    assert_eq!(block_on(db.select_from("spell").select_all().execute()).unwrap().len(), 3);
}
