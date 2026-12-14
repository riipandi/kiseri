//! Decoding rows into your own structs with `#[derive(Debug, FromRow)]`: matching columns by field name,
//! `Option` for nullable columns, the `rename`, `default`, `try_from`, and `flatten` attributes, and
//! the `_as` execute methods.
//!
//! Run it with `cargo run -p kiseri-sqlite --example 05_from_row`.

use kiseri::dialect::sqlite::SqliteDialect;
use kiseri::{Error, FromRow, Kiseri};
use kiseri_sqlite::SqliteDriver;

/// Each field reads the column of the same name.
#[derive(Debug, FromRow)]
struct Wizard {
    id: i64,
    first_name: String,
    last_name: String,
    // A nullable column needs an `Option`; reading null as `String` is a decode error.
    wand: Option<String>,
}

/// A group of columns that several structs share, read from the same row.
#[derive(Debug, FromRow)]
struct Name {
    first_name: String,
    last_name: String,
}

#[derive(Debug, FromRow)]
struct Student {
    #[kiseri(flatten)]
    name: Name,
    // The column is called `year`; the field has a clearer name.
    #[kiseri(rename = "year")]
    school_year: u8,
    // `year` is stored as `i64`; `try_from` reads it as that and converts, failing if it does not fit.
    #[kiseri(try_from = "i64")]
    id: u32,
    // Not selected below, so it takes `Default::default()` instead of failing.
    #[kiseri(default)]
    owl: String,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> kiseri::Result<()> {
    let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory()?));
    db.schema()
        .create_table("wizard")
        .add_column_with("id", "integer", |column| column.primary_key())
        .add_column_with("first_name", "text", |column| column.not_null())
        .add_column_with("last_name", "text", |column| column.not_null())
        .add_column_with("year", "integer", |column| column.not_null())
        .add_column("wand", "text")
        .execute()
        .await?;
    db.insert_into("wizard")
        .values([
            [
                ("first_name", "Harry".into()),
                ("last_name", "Potter".into()),
                ("year", 5.into()),
                ("wand", "Holly".into()),
            ],
            [
                ("first_name", "Luna".into()),
                ("last_name", "Lovegood".into()),
                ("year", 4.into()),
                ("wand", kiseri::Value::Null),
            ],
        ])
        .execute()
        .await?;

    let wizards = db
        .select_from("wizard")
        .select(["id", "first_name", "last_name", "wand"])
        .order_by("id")
        .execute_as::<Wizard>()
        .await?;
    for wizard in &wizards {
        println!(
            "{} {} {}: wand {:?}",
            wizard.id, wizard.first_name, wizard.last_name, wizard.wand
        );
    }

    let student = db
        .select_from("wizard")
        .select(["id", "first_name", "last_name", "year"])
        .where_("last_name", "=", "Lovegood")
        .execute_take_first_or_throw_as::<Student>()
        .await?;
    println!(
        "{} {} is in year {} (id {}, owl {:?})",
        student.name.first_name, student.name.last_name, student.school_year, student.id, student.owl
    );

    // `Option<T>` for a row that may not exist, `NoResult` for one that must.
    let nobody = db
        .select_from("wizard")
        .select(["id", "first_name", "last_name", "wand"])
        .where_("id", "=", 99);
    println!("take first: {}", nobody.execute_take_first_as::<Wizard>().await?.is_none());
    let error = nobody.execute_take_first_or_throw_as::<Wizard>().await.unwrap_err();
    println!("take first or throw: {error}");

    // A column the struct needs but the query left out names the column.
    let error = db
        .select_from("wizard")
        .select(["id"])
        .execute_as::<Wizard>()
        .await
        .unwrap_err();
    assert!(matches!(error, Error::ColumnNotFound { .. }));
    println!("{error}");
    Ok(())
}
