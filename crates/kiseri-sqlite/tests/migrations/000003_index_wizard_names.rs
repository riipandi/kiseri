//! Runs outside a transaction, as `create index concurrently` must on Postgres.

use kiseri::{QueryCreator, Result};

pub const TRANSACTION: bool = false;

pub async fn up(db: &QueryCreator) -> Result<()> {
    db.schema()
        .create_index("wizard_first_name_idx")
        .on("wizard")
        .column("first_name")
        .execute()
        .await
}

pub async fn down(db: &QueryCreator) -> Result<()> {
    db.schema().drop_index("wizard_first_name_idx").execute().await
}
