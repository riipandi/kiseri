//! The first steps: open a database, create a table with the schema builder, insert rows, select
//! them, and read the values out of a `Row`.
//!
//! Run it with `cargo run -p kiseri-sqlite --example 01_basic`.

use kiseri::Kiseri;
use kiseri::dialect::sqlite::SqliteDialect;
use kiseri_sqlite::SqliteDriver;

// The SQLite driver needs no async runtime; tokio only runs `main`.
#[tokio::main(flavor = "current_thread")]
async fn main() -> kiseri::Result<()> {
    // A private in-memory database. `SqliteDriver::open(path)` opens a file instead.
    let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory()?));

    db.schema()
        .create_table("wizard")
        .add_column_with("id", "integer", |column| column.primary_key())
        .add_column_with("first_name", "text", |column| column.not_null())
        .add_column_with("last_name", "text", |column| column.not_null())
        .add_column("wand", "text")
        .execute()
        .await?;

    // Every value is bound as a parameter; a row is a list of (column, value) pairs.
    db.insert_into("wizard")
        .values([
            [
                ("first_name", "Harry".into()),
                ("last_name", "Potter".into()),
                ("wand", "Holly and phoenix".into()),
            ],
            [
                ("first_name", "Hermione".into()),
                ("last_name", "Granger".into()),
                ("wand", "Vine and dragon".into()),
            ],
            // No wand: the column stays null.
            [
                ("first_name", "Neville".into()),
                ("last_name", "Longbottom".into()),
                ("wand", kiseri::Value::Null),
            ],
        ])
        .execute()
        .await?;

    let query = db
        .select_from("wizard")
        .select(["id", "first_name", "wand"])
        .order_by("id");
    println!("sql: {}", query.compile()?.sql);

    for row in query.execute().await? {
        // `get` converts the column to the type you name; a column that can be null reads as `Option`.
        let id: i64 = row.get("id")?;
        let first_name: String = row.get("first_name")?;
        let wand: Option<String> = row.get("wand")?;
        println!("{id}: {first_name}, wand: {wand:?}");
    }

    // A row can also be read by position, and it knows its column names.
    let row = db
        .select_from("wizard")
        .select(["last_name"])
        .where_("id", "=", 2)
        .execute_take_first_or_throw()
        .await?;
    println!("columns {:?}, first value {}", row.columns(), row.get::<String>(0)?);
    Ok(())
}
