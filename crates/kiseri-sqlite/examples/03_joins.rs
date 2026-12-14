//! Joining houses and wizards: table aliases, `inner_join`, `left_join`, a join with a filter,
//! `select_all_from`, and grouping with `group_by` and `having`.
//!
//! Run it with `cargo run -p kiseri-sqlite --example 03_joins`.

use kiseri::Kiseri;
use kiseri::dialect::sqlite::SqliteDialect;
use kiseri::sql;
use kiseri_sqlite::SqliteDriver;

#[tokio::main(flavor = "current_thread")]
async fn main() -> kiseri::Result<()> {
    let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory()?));
    db.schema()
        .create_table("house")
        .add_column_with("id", "integer", |column| column.primary_key())
        .add_column_with("name", "text", |column| column.not_null())
        .execute()
        .await?;
    db.schema()
        .create_table("wizard")
        .add_column_with("id", "integer", |column| column.primary_key())
        .add_column_with("first_name", "text", |column| column.not_null())
        .add_column_with("house_id", "integer", |column| column.references("house.id"))
        .execute()
        .await?;
    db.insert_into("house")
        .values([
            [("id", 1.into()), ("name", "Gryffindor".into())],
            [("id", 2.into()), ("name", "Slytherin".into())],
            // No wizard below belongs to Ravenclaw.
            [("id", 3.into()), ("name", "Ravenclaw".into())],
        ])
        .execute()
        .await?;
    db.insert_into("wizard")
        .values([
            [("first_name", "Harry".into()), ("house_id", 1.into())],
            [("first_name", "Hermione".into()), ("house_id", 1.into())],
            [("first_name", "Draco".into()), ("house_id", 2.into())],
            // Not sorted yet, so there is no house to join.
            [("first_name", "Tom".into()), ("house_id", kiseri::Value::Null)],
        ])
        .execute()
        .await?;

    // `table as alias` in the table and in the join; `column as alias` in the selection.
    let query = db
        .select_from("wizard as w")
        .inner_join("house as h", "h.id", "w.house_id")
        .select(["w.first_name", "h.name as house"])
        .order_by("w.id");
    println!("{}", query.compile()?.sql);
    println!("inner join:");
    for row in query.execute().await? {
        println!("  {} -> {}", row.get::<String>("first_name")?, row.get::<String>("house")?);
    }

    // A left join keeps the wizards with no house; the house column is then null.
    let rows = db
        .select_from("wizard as w")
        .left_join("house as h", "h.id", "w.house_id")
        .select(["w.first_name", "h.name as house"])
        .order_by("w.id")
        .execute()
        .await?;
    println!("left join:");
    for row in &rows {
        println!(
            "  {} -> {:?}",
            row.get::<String>("first_name")?,
            row.get::<Option<String>>("house")?
        );
    }

    // Starting from the other side lists the houses with nobody in them.
    let rows = db
        .select_from("house as h")
        .left_join("wizard as w", "w.house_id", "h.id")
        .select(["h.name"])
        .where_("w.id", "is", None::<i64>)
        .execute()
        .await?;
    println!("houses with no wizard: {}", rows[0].get::<String>("name")?);

    // `select_all_from("w")` selects `"w".*`; the filter compares a column of the joined table.
    let rows = db
        .select_from("wizard as w")
        .inner_join("house as h", "h.id", "w.house_id")
        .select_all_from("w")
        .where_("h.name", "=", "Slytherin")
        .execute()
        .await?;
    println!(
        "Slytherin columns {:?}: {}",
        rows[0].columns(),
        rows[0].get::<String>("first_name")?
    );

    // `select` takes column names only, so an aggregate cannot be selected; `having` can still
    // filter on one through raw SQL.
    let rows = db
        .select_from("wizard")
        .select(["house_id"])
        .group_by("house_id")
        .having(sql::raw("count(*)"), ">", 1)
        .execute()
        .await?;
    println!("houses with more than one wizard: {:?}", rows[0].get::<i64>("house_id")?);
    Ok(())
}
