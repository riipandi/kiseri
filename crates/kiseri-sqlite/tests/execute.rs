//! SQLite's own error text. Query execution, values, row decoding, and error kinds run on every
//! driver in `conformance.rs`.

#![cfg(feature = "driver")]

mod common;

use kiseri::Error;

use common::{block_on, seeded};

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
