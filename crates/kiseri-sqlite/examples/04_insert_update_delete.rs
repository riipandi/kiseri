//! Writing rows: multi-row `insert_into`, `returning`, `update_table` with `set`,
//! `delete_from`, and the counts that `execute_result` reports.
//!
//! Run it with `cargo run -p kiseri-sqlite --example 04_insert_update_delete`.

use kiseri::dialect::sqlite::SqliteDialect;
use kiseri::sql;
use kiseri::{Kiseri, Value};
use kiseri_sqlite::SqliteDriver;

#[tokio::main(flavor = "current_thread")]
async fn main() -> kiseri::Result<()> {
    let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory()?));
    db.schema()
        .create_table("artifact")
        .add_column_with("id", "integer", |column| column.primary_key())
        .add_column_with("name", "text", |column| column.not_null())
        .add_column("location", "text")
        .add_column_with("visits", "integer", |column| column.not_null().default_to(0))
        .execute()
        .await?;

    // A statement without `returning` reports counts. SQLite also gives the id of the last row.
    let inserted = db
        .insert_into("artifact")
        .values([
            [("name", "Cryptex".into()), ("location", "Louvre".into())],
            [("name", "Priory Keystone".into()), ("location", "Saint-Sulpice".into())],
            [("name", "Chalice".into()), ("location", Value::Null)],
        ])
        .execute_result()
        .await?;
    println!("{inserted:?}");

    // With `returning` the same insert gives rows back, so a generated id needs no second query.
    let row = db
        .insert_into("artifact")
        .values([("name", "Daedalus Mask".into()), ("location", "Gringotts".into())])
        .returning(["id", "name"])
        .execute_take_first_or_throw()
        .await?;
    println!("new row {} has id {}", row.get::<String>("name")?, row.get::<i64>("id")?);

    // `set` binds a value. It also takes an expression, here raw SQL for `visits + 1`, because
    // the builder has no arithmetic.
    let updated = db
        .update_table("artifact")
        .set("location", "Hogwarts")
        .where_("location", "is", None::<&str>)
        .execute_result()
        .await?;
    println!("{updated:?}");
    let cryptex = db
        .update_table("artifact")
        .set("visits", sql::raw("visits + 1"))
        .where_("name", "=", "Cryptex")
        .returning(["name", "visits"])
        .execute_take_first_or_throw()
        .await?;
    println!("{} has {} visit", cryptex.get::<String>("name")?, cryptex.get::<i64>("visits")?);

    // `returning` on an update gives the changed rows after the change.
    let rows = db
        .update_table("artifact")
        .set("location", "Rosslyn Chapel")
        .where_("name", "=", "Priory Keystone")
        .returning(["name", "location"])
        .execute()
        .await?;
    println!(
        "{} is now at {}",
        rows[0].get::<String>("name")?,
        rows[0].get::<String>("location")?
    );

    let deleted = db
        .delete_from("artifact")
        .where_("location", "in", ["Gringotts", "Hogwarts"])
        .execute_result()
        .await?;
    println!("{deleted:?}");

    // A delete without a `where_` removes every row; `returning` lists them.
    let rows = db.delete_from("artifact").returning("name").execute().await?;
    let names: Vec<String> = rows.iter().map(|row| row.get("name")).collect::<kiseri::Result<_>>()?;
    println!("deleted the rest: {names:?}");
    Ok(())
}
