//! Seeds the wizards of the houses the SQL seed made.

use kiseri::{QueryCreator, Result};

pub async fn seed(db: &QueryCreator) -> Result<()> {
    db.insert_into("wizard")
        .values([("first_name", "Harry".into()), ("house_id", 1.into())])
        .execute()
        .await?;
    db.insert_into("wizard")
        .values([("first_name", "Luna".into()), ("house_id", 2.into())])
        .execute()
        .await?;
    Ok(())
}
