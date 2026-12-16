//! Creates the house table with the schema builder; `down` drops it.

use kiseri::{QueryCreator, Result};

pub async fn up(db: &QueryCreator) -> Result<()> {
    db.schema()
        .create_table("house")
        .add_column_with("id", "integer", |column| column.primary_key())
        .add_column_with("name", "text", |column| column.not_null().unique())
        .execute()
        .await
}

pub async fn down(db: &QueryCreator) -> Result<()> {
    db.schema().drop_table("house").execute().await
}
