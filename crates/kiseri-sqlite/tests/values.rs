//! Every `Value` variant stored and read back. The feature variants need the crate's features.

#![cfg(feature = "driver")]

mod common;

use kiseri::{Kiseri, Value};

use common::{block_on, run, seeded};

const ARTIFACTS: &[&str] = &["create table artifact (
    id integer primary key,
    label text,
    count integer,
    weight real,
    flag boolean,
    payload blob,
    doc text,
    uid blob,
    day text,
    at_time text,
    moment text,
    instant text
)"];

fn artifacts() -> (kiseri_sqlite::SqliteDriver, Kiseri) {
    let (driver, db) = seeded();
    block_on(run(&driver, ARTIFACTS)).unwrap();
    (driver, db)
}

fn insert(db: &Kiseri, column: &str, value: Value) {
    block_on(db.insert_into("artifact").values([(column, value)]).execute_result()).unwrap();
}

fn read(db: &Kiseri, column: &str) -> Value {
    let row = block_on(
        db.select_from("artifact")
            .select([column])
            .order_by("id")
            .execute_take_first_or_throw(),
    )
    .unwrap();
    row.values()[0].clone()
}

#[test]
fn core_variants_round_trip() {
    let (_driver, db) = artifacts();
    for (column, value, back) in [
        ("label", Value::from("Nimbus 2000"), Value::from("Nimbus 2000")),
        ("count", Value::from(i64::MIN), Value::I64(i64::MIN)),
        ("count", Value::from(i64::MAX), Value::I64(i64::MAX)),
        ("weight", Value::from(2.5_f64), Value::F64(2.5)),
        ("flag", Value::from(true), Value::I64(1)),
        ("payload", Value::Bytes(vec![0, 255, 7]), Value::Bytes(vec![0, 255, 7])),
        ("label", Value::Null, Value::Null),
    ] {
        block_on(db.delete_from("artifact").execute_result()).unwrap();
        insert(&db, column, value);
        assert_eq!(read(&db, column), back, "column {column}");
    }
}

#[test]
fn a_bool_decodes_from_the_stored_integer() {
    let (_driver, db) = artifacts();
    insert(&db, "flag", Value::Bool(false));
    let row = block_on(
        db.select_from("artifact")
            .select(["flag"])
            .execute_take_first_or_throw(),
    )
    .unwrap();
    assert!(!row.get::<bool>("flag").unwrap());
}

#[test]
fn text_with_quotes_and_unicode_is_bound_not_spliced() {
    let (_driver, db) = artifacts();
    let nasty = "Dobby's \"sock\"; drop table artifact; -- 🧦";
    insert(&db, "label", nasty.into());
    assert_eq!(read(&db, "label"), Value::from(nasty));
    assert_eq!(
        block_on(db.select_from("artifact").select_all().execute())
            .unwrap()
            .len(),
        1
    );
}

#[cfg(feature = "json")]
#[test]
fn json_round_trips_as_text() {
    let (_driver, db) = artifacts();
    let doc = serde_json::json!({ "wand": { "wood": "holly", "core": "phoenix feather" }, "inches": 11 });
    insert(&db, "doc", Value::Json(doc.clone()));
    let row = block_on(db.select_from("artifact").select(["doc"]).execute_take_first_or_throw()).unwrap();
    assert!(matches!(row.values()[0], Value::Text(_)));
    assert_eq!(row.get::<serde_json::Value>("doc").unwrap(), doc);
}

#[cfg(feature = "uuid")]
#[test]
fn uuid_round_trips_as_a_sixteen_byte_blob() {
    let (_driver, db) = artifacts();
    let uid = uuid::Uuid::from_u128(0x6ba7_b810_9dad_11d1_80b4_00c0_4fd4_30c8);
    insert(&db, "uid", Value::Uuid(uid));
    let row = block_on(db.select_from("artifact").select(["uid"]).execute_take_first_or_throw()).unwrap();
    assert_eq!(row.values()[0], Value::Bytes(uid.as_bytes().to_vec()));
    assert_eq!(row.get::<uuid::Uuid>("uid").unwrap(), uid);
}

#[cfg(feature = "jiff")]
#[test]
fn dates_and_timestamps_round_trip_as_text() {
    use jiff::civil::{date, time};

    let (_driver, db) = artifacts();
    let day = date(1991, 7, 31);
    let at_time = time(23, 59, 58, 123_000_000);
    let moment = date(1980, 7, 31).at(0, 0, 1, 0);
    let instant = "1997-06-26T10:00:00.5+01:00".parse::<jiff::Timestamp>().unwrap();
    for (column, value) in [
        ("day", Value::Date(day)),
        ("at_time", Value::Time(at_time)),
        ("moment", Value::DateTime(moment)),
        ("instant", Value::Timestamp(instant)),
    ] {
        insert(&db, column, value);
    }
    let rows = block_on(
        db.select_from("artifact")
            .select(["day", "at_time", "moment", "instant"])
            .execute(),
    )
    .unwrap();
    assert_eq!(rows.len(), 4);
    let stored = |column: &str| {
        rows.iter()
            .find_map(|row| match row.get::<Option<String>>(column) {
                Ok(Some(text)) => Some(text),
                _ => None,
            })
            .unwrap()
    };
    assert_eq!(stored("day"), "1991-07-31");
    assert_eq!(stored("at_time"), "23:59:58.123");
    assert_eq!(stored("moment"), "1980-07-31T00:00:01");
    assert_eq!(stored("instant"), "1997-06-26T09:00:00.5Z");

    let parsed = |column: &str| {
        rows.iter()
            .find(|row| row.get::<Option<String>>(column).is_ok_and(|v| v.is_some()))
            .unwrap()
            .clone()
    };
    assert_eq!(parsed("day").get::<jiff::civil::Date>("day").unwrap(), day);
    assert_eq!(parsed("at_time").get::<jiff::civil::Time>("at_time").unwrap(), at_time);
    assert_eq!(parsed("moment").get::<jiff::civil::DateTime>("moment").unwrap(), moment);
    assert_eq!(parsed("instant").get::<jiff::Timestamp>("instant").unwrap(), instant);
}
