//! JSON, UUID, and date and time values: how each is stored in SQLite and read back as its Rust
//! type. Needs the `json`, `uuid`, and `jiff` features of `kiseri-sqlite`.
//!
//! Run it with `cargo run -p kiseri-sqlite --example 11_value_types --features json,uuid,jiff`.

use jiff::Timestamp;
use jiff::civil::date;
use kiseri::dialect::sqlite::SqliteDialect;
use kiseri::{Kiseri, Value};
use kiseri_sqlite::SqliteDriver;
use serde_json::json;
use uuid::Uuid;

#[tokio::main(flavor = "current_thread")]
// `Box<dyn Error>` takes both kiseri's errors and the parse error of `jiff`.
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory()?));
    // SQLite has no types for these, so each column uses the storage class the driver writes.
    db.schema()
        .create_table("owl")
        .add_column_with("id", "blob", |column| column.primary_key())
        .add_column_with("name", "text", |column| column.not_null())
        .add_column("profile", "text")
        .add_column("hatched", "date")
        .add_column("first_flight", "text")
        .execute()
        .await?;

    let hedwig = Uuid::from_u128(0x6ba7_b810_9dad_11d1_80b4_00c0_4fd4_30c8);
    let profile = json!({ "species": "snowy owl", "carries": ["letters", "parcels"] });
    let first_flight: Timestamp = "1991-07-31T09:00:00+01:00".parse()?;

    // Each value goes in as a parameter, with no wrapper, and the driver picks the stored form.
    db.insert_into("owl")
        .values([
            ("id", Value::from(hedwig)),
            ("name", "Hedwig".into()),
            ("profile", Value::from(profile.clone())),
            ("hatched", Value::from(date(1980, 7, 31))),
            ("first_flight", Value::from(first_flight)),
        ])
        .execute_result()
        .await?;

    // Compare against a `Uuid` the same way: it is bound as the 16-byte blob it is stored as.
    let row = db
        .select_from("owl")
        .select_all()
        .where_("id", "=", hedwig)
        .execute_take_first_or_throw()
        .await?;

    // What is stored: the id as a 16-byte blob, the JSON as text, and the dates as ISO 8601 text
    // (the timestamp converted to UTC).
    println!("id, as bytes: {}", row.get::<Vec<u8>>("id")?.len());
    println!("profile, as text: {}", row.get::<String>("profile")?);
    println!("hatched, as text: {}", row.get::<String>("hatched")?);
    println!("first flight, as text: {}", row.get::<String>("first_flight")?);

    // What you read: the Rust types, decoded from those stored forms.
    println!("id: {}", row.get::<Uuid>("id")?);
    println!("species: {}", row.get::<serde_json::Value>("profile")?["species"]);
    println!("hatched: {}", row.get::<jiff::civil::Date>("hatched")?);
    println!("first flight: {}", row.get::<Timestamp>("first_flight")?);
    Ok(())
}
