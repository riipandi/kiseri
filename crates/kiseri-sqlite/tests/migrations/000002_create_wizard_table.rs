//! Creates the wizard table and seeds it; it has no `down`, so it cannot be rolled back.

use kiseri::{QueryCreator, Result};

pub async fn up(db: &QueryCreator) -> Result<()> {
    db.schema()
        .create_table("wizard")
        .add_column_with("id", "integer", |column| column.primary_key())
        .add_column_with("first_name", "text", |column| column.not_null())
        .add_column_with("house_id", "integer", |column| column.references("house.id"))
        .execute()
        .await?;
    db.insert_into("wizard")
        .values([("first_name", "Luna".into()), ("house_id", 2.into())])
        .execute()
        .await?;
    Ok(())
}
