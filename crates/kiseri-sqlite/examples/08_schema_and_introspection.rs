//! Changing a database's structure and reading it back: `create_table` with constraints, `alter_table`,
//! indexes, `drop_table`, and `introspection().get_tables()`.
//!
//! Run it with `cargo run -p kiseri-sqlite --example 08_schema_and_introspection`.

use kiseri::dialect::sqlite::SqliteDialect;
use kiseri::operation_node::OnModifyForeignAction;
use kiseri::{Kiseri, Result};
use kiseri_sqlite::SqliteDriver;

async fn print_tables(db: &Kiseri) -> Result<()> {
    for table in db.introspection().get_tables().await? {
        println!("{} (view: {})", table.name, table.is_view);
        for column in &table.columns {
            println!(
                "  {} {} nullable={} default={}",
                column.name, column.data_type, column.is_nullable, column.has_default_value
            );
        }
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory()?));

    db.schema()
        .create_table("house")
        .add_column_with("id", "integer", |column| column.primary_key())
        .add_column_with("name", "text", |column| column.not_null().unique())
        .execute()
        .await?;
    db.schema()
        .create_table("wizard")
        // Safe to run twice.
        .if_not_exists()
        .add_column_with("id", "integer", |column| column.primary_key())
        .add_column_with("first_name", "text", |column| column.not_null())
        .add_column_with("last_name", "text", |column| column.not_null())
        .add_column_with("house_id", "integer", |column| {
            column.references("house.id").on_delete(OnModifyForeignAction::SetNull)
        })
        .add_column_with("wand", "text", |column| column.default_to("Unknown"))
        .execute()
        .await?;
    println!("--- created");
    print_tables(&db).await?;

    // SQLite takes one `alter table` change per statement.
    db.schema()
        .alter_table("wizard")
        .add_column("patronus", "text")
        .execute()
        .await?;
    db.schema()
        .alter_table("wizard")
        .rename_column("patronus", "animal")
        .execute()
        .await?;
    db.schema().alter_table("wizard").drop_column("wand").execute().await?;
    db.schema().alter_table("wizard").rename_to("student").execute().await?;
    println!("--- altered");
    print_tables(&db).await?;

    // An index on two columns, and a unique one that only covers rows with a house.
    db.schema()
        .create_index("student_name_idx")
        .on("student")
        .columns(["last_name", "first_name"])
        .execute()
        .await?;
    let index = db
        .schema()
        .create_index("student_house_idx")
        .unique()
        .on("student")
        .column("house_id")
        .where_("house_id", "is not", kiseri::sql::raw("null"));
    // `compile` shows the statement without running it; a default or a partial index condition is
    // written into the text, because DDL cannot take parameters.
    println!("--- {}", index.compile()?.sql);
    index.execute().await?;
    db.schema().drop_index("student_name_idx").if_exists().execute().await?;

    db.schema().drop_table("student").execute().await?;
    db.schema().drop_table("student").if_exists().execute().await?;
    println!("--- dropped");
    print_tables(&db).await?;
    Ok(())
}
