//! Values both ways: what binds as a parameter and what a column reads back as.

#![cfg(feature = "driver")]

mod common;

use kiseri::{Error, Kiseri, Value, sql};
use kiseri_duckdb::{DuckdbDialect, DuckdbDriver};

use common::{block_on, run};

fn db_with(statements: &[&'static str]) -> Kiseri {
    let driver = DuckdbDriver::open_in_memory().unwrap();
    block_on(run(&driver, statements)).unwrap();
    Kiseri::new(DuckdbDialect::new(driver))
}

#[test]
fn numbers_text_booleans_and_blobs_round_trip() {
    let db = db_with(&["create table relic (id integer, weight double, name varchar, sealed boolean, key blob)"]);
    block_on(
        db.insert_into("relic")
            .values([
                ("id", 7.into()),
                ("weight", 1.5.into()),
                ("name", "Cryptex".into()),
                ("sealed", true.into()),
                ("key", Value::Bytes(vec![0, 1, 255])),
            ])
            .execute(),
    )
    .unwrap();
    let row = block_on(db.select_from("relic").select_all().execute_take_first_or_throw()).unwrap();
    assert_eq!(row.get::<i64>("id").unwrap(), 7);
    assert_eq!(row.get::<f64>("weight").unwrap(), 1.5);
    assert_eq!(row.get::<String>("name").unwrap(), "Cryptex");
    assert!(row.get::<bool>("sealed").unwrap());
    assert_eq!(row.get::<Vec<u8>>("key").unwrap(), vec![0, 1, 255]);
}

#[test]
fn every_integer_width_reads_as_i64_and_a_large_one_fails_by_column() {
    let db = db_with(&[]);
    let row = block_on(
        sql::raw(
            "select 1::tinyint a, 2::smallint b, 3::integer c, 4::bigint d, 5::utinyint e, 6::usmallint f,
                    7::uinteger g, 8::ubigint h, 9::hugeint i, 10::uhugeint j",
        )
        .execute(&db),
    )
    .unwrap()
    .remove(0);
    for (column, expected) in ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"].into_iter().zip(1..) {
        assert_eq!(row.get::<i64>(column).unwrap(), expected, "{column}");
    }

    let error =
        block_on(sql::raw("select 170141183460469231731687303715884105727::hugeint as big").execute(&db)).unwrap_err();
    assert!(matches!(error, Error::Decode { .. }), "{error:?}");
    assert!(error.to_string().contains("big"), "{error}");

    // `sum` over integers is a HUGEINT, and reads when it fits.
    let row = block_on(sql::raw("select sum(range) as total from range(10)").execute(&db))
        .unwrap()
        .remove(0);
    assert_eq!(row.get::<i64>("total").unwrap(), 45);
}

#[test]
fn a_decimal_reads_as_exact_text() {
    let db = db_with(&["create table relic (price decimal(10, 2))"]);
    block_on(sql::raw("insert into relic values (19.90), (-0.05)").execute(&db)).unwrap();
    let rows = block_on(db.select_from("relic").select_all().execute()).unwrap();
    assert_eq!(rows[0].get::<String>("price").unwrap(), "19.90");
    assert_eq!(rows[1].get::<String>("price").unwrap(), "-0.05");
}

#[cfg(feature = "uuid")]
#[test]
fn a_uuid_binds_and_reads_back() {
    let db = db_with(&["create table relic (id uuid, label varchar)"]);
    let id = uuid::Uuid::parse_str("f81d4fae-7dec-11d0-a765-00a0c91e6bf6").unwrap();
    block_on(
        db.insert_into("relic")
            .values([("id", Value::Uuid(id)), ("label", "Grail".into())])
            .execute(),
    )
    .unwrap();
    let row = block_on(db.select_from("relic").select_all().execute_take_first_or_throw()).unwrap();
    assert_eq!(row.get::<uuid::Uuid>("id").unwrap(), id);
}

#[cfg(feature = "json")]
#[test]
fn json_binds_as_text_and_reads_back() {
    let db = db_with(&["create table relic (meta json)"]);
    let meta = serde_json::json!({"keeper": "Langdon", "pages": [1, 2]});
    block_on(
        db.insert_into("relic")
            .values([("meta", Value::Json(meta.clone()))])
            .execute(),
    )
    .unwrap();
    let row = block_on(db.select_from("relic").select_all().execute_take_first_or_throw()).unwrap();
    assert_eq!(row.get::<serde_json::Value>("meta").unwrap(), meta);
}

#[test]
fn a_list_or_a_struct_fails_to_decode_and_a_cast_reads() {
    let db = db_with(&[]);
    let error = block_on(sql::raw("select [1, 2] as numbers").execute(&db)).unwrap_err();
    assert!(matches!(error, Error::Decode { .. }), "{error:?}");
    assert!(error.to_string().contains("numbers"), "{error}");
    let rows = block_on(sql::raw("select [1, 2]::varchar as numbers").execute(&db)).unwrap();
    assert_eq!(rows[0].get::<String>("numbers").unwrap(), "[1, 2]");
}

#[cfg(feature = "jiff")]
mod jiff_values {
    use super::*;

    #[test]
    fn dates_times_and_timestamps_round_trip() {
        let db = db_with(&["create table scene (day date, clock time, local timestamp, instant timestamptz)"]);
        let day: jiff::civil::Date = "1996-07-31".parse().unwrap();
        let at: jiff::civil::Time = "09:30:05.123456".parse().unwrap();
        let local: jiff::civil::DateTime = "2003-03-18T12:04:32.5".parse().unwrap();
        let instant: jiff::Timestamp = "2013-05-14T08:15:00Z".parse().unwrap();
        block_on(
            db.insert_into("scene")
                .values([
                    ("day", Value::Date(day)),
                    ("clock", Value::Time(at)),
                    ("local", Value::DateTime(local)),
                    ("instant", Value::Timestamp(instant)),
                ])
                .execute(),
        )
        .unwrap();
        let row = block_on(db.select_from("scene").select_all().execute_take_first_or_throw()).unwrap();
        assert_eq!(row.get::<jiff::civil::Date>("day").unwrap(), day);
        assert_eq!(row.get::<jiff::civil::Time>("clock").unwrap(), at);
        assert_eq!(row.get::<jiff::civil::DateTime>("local").unwrap(), local);
        assert_eq!(row.get::<jiff::Timestamp>("instant").unwrap(), instant);
    }

    #[test]
    fn a_date_before_the_epoch_and_an_infinite_one() {
        let db = db_with(&["create table scene (day date)"]);
        let day: jiff::civil::Date = "1666-09-02".parse().unwrap();
        block_on(db.insert_into("scene").values([("day", Value::Date(day))]).execute()).unwrap();
        let row = block_on(db.select_from("scene").select_all().execute_take_first_or_throw()).unwrap();
        assert_eq!(row.get::<jiff::civil::Date>("day").unwrap(), day);
        let error = block_on(sql::raw("select 'infinity'::date as day").execute(&db)).unwrap_err();
        assert!(matches!(error, Error::Decode { .. }), "{error:?}");
    }
}

#[cfg(not(feature = "jiff"))]
#[test]
fn a_date_without_the_jiff_feature_fails_with_a_hint() {
    let db = db_with(&[]);
    let error = block_on(sql::raw("select date '1996-07-31' as day").execute(&db)).unwrap_err();
    assert!(error.to_string().contains("jiff"), "{error}");
    let rows = block_on(sql::raw("select date '1996-07-31'::varchar as day").execute(&db)).unwrap();
    assert_eq!(rows[0].get::<String>("day").unwrap(), "1996-07-31");
}
