//! Inserts a row and then fails, so the seed must leave nothing behind.

use kiseri::{QueryCreator, Result};

pub async fn seed(db: &QueryCreator) -> Result<()> {
    db.insert_into("wizard")
        .values([("first_name", "Draco".into()), ("house_id", 1.into())])
        .execute()
        .await?;
    db.schema().drop_table("azkaban").execute().await
}
