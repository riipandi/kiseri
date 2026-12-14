//! Every builder run against an in-memory SQLite database.

#![cfg(feature = "driver")]

mod common;

use kiseri::Kiseri;
use kiseri::{DatabaseErrorKind, Error, FromRow, Value};

use common::{block_on, seeded};

#[derive(Debug, PartialEq, FromRow)]
struct Wizard {
    first_name: String,
    last_name: String,
    year: Option<i32>,
}

fn kind_of(error: &Error) -> Option<DatabaseErrorKind> {
    match error {
        Error::Database(error) => Some(error.kind()),
        _ => None,
    }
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
