//! Filtering with `where_` (comparisons, `in`, `like`, `is null`, `and`/`or` groups), sorting with
//! `order_by`, paging with `limit` and `offset`, and reading one row with `execute_take_first` and
//! `execute_take_first_or_throw`.
//!
//! Run it with `cargo run -p kiseri-sqlite --example 02_filtering_and_sorting`.

use kiseri::dialect::sqlite::SqliteDialect;
use kiseri::{Error, Kiseri, Row};
use kiseri_sqlite::SqliteDriver;

fn names(rows: &[Row]) -> kiseri::Result<Vec<String>> {
    rows.iter().map(|row| row.get("first_name")).collect()
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> kiseri::Result<()> {
    let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory()?));
    db.schema()
        .create_table("wizard")
        .add_column_with("id", "integer", |column| column.primary_key())
        .add_column_with("first_name", "text", |column| column.not_null())
        .add_column_with("last_name", "text", |column| column.not_null())
        .add_column("year", "integer")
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
                ("first_name", "Hermione".into()),
                ("last_name", "Granger".into()),
                ("year", 5.into()),
                ("wand", "Vine".into()),
            ],
            [
                ("first_name", "Ron".into()),
                ("last_name", "Weasley".into()),
                ("year", 5.into()),
                ("wand", "Willow".into()),
            ],
            [
                ("first_name", "Luna".into()),
                ("last_name", "Lovegood".into()),
                ("year", 4.into()),
                ("wand", kiseri::Value::Null),
            ],
            [
                ("first_name", "Cedric".into()),
                ("last_name", "Diggory".into()),
                ("year", 6.into()),
                ("wand", "Ash".into()),
            ],
        ])
        .execute()
        .await?;

    // `where_(column, operator, value)`: the operator is its SQL spelling, the value is bound.
    let fifth_years = db
        .select_from("wizard")
        .select(["first_name", "year"])
        .where_("year", ">=", 5);
    println!("{}", fifth_years.compile()?.sql);
    println!("year >= 5: {:?}", names(&fifth_years.order_by("first_name").execute().await?)?);

    // Calling `where_` twice joins the conditions with `and`.
    let rows = db
        .select_from("wizard")
        .select(["first_name"])
        .where_("year", "=", 5)
        .where_("last_name", "like", "%o%")
        .execute()
        .await?;
    println!("year 5 and a last name with an o: {:?}", names(&rows)?);

    // A list binds one parameter per item.
    let rows = db
        .select_from("wizard")
        .select(["first_name"])
        .where_("last_name", "in", ["Potter", "Diggory"])
        .order_by("id")
        .execute()
        .await?;
    println!("in a list: {:?}", names(&rows)?);

    // `None` compiles to `is null`.
    let rows = db
        .select_from("wizard")
        .select(["first_name"])
        .where_("wand", "is", None::<&str>)
        .execute()
        .await?;
    println!("no wand: {:?}", names(&rows)?);

    // `or` needs a group, which `where_expr` builds.
    let rows = db
        .select_from("wizard")
        .select(["first_name"])
        .where_expr(|eb| eb.or([eb.cmp("year", "=", 4), eb.cmp("last_name", "=", "Diggory")]))
        .order_by("id")
        .execute()
        .await?;
    println!("year 4 or a Diggory: {:?}", names(&rows)?);

    // Sort keys are applied in the order given; a pair sets the direction.
    let rows = db
        .select_from("wizard")
        .select(["first_name"])
        .order_by(("year", "desc"))
        .order_by("first_name")
        .execute()
        .await?;
    println!("by year, newest first: {:?}", names(&rows)?);

    // Page 2 of 2 rows per page. Without an `order_by` the page contents are not defined.
    let page = db
        .select_from("wizard")
        .select(["first_name"])
        .order_by("id")
        .limit(2)
        .offset(2)
        .execute()
        .await?;
    println!("page 2: {:?}", names(&page)?);

    // One row: `None` when nothing matches, or an error when you need the row to exist.
    let nobody = db
        .select_from("wizard")
        .select(["first_name"])
        .where_("last_name", "=", "Riddle");
    println!("take first: {:?}", nobody.execute_take_first().await?.is_some());
    match nobody.execute_take_first_or_throw().await {
        Err(Error::NoResult) => println!("take first or throw: no row, as an error"),
        other => println!("unexpected: {other:?}"),
    }
    Ok(())
}
