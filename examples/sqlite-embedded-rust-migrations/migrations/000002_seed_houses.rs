//! Inserts the four houses with the query builder; `down` removes them again.

use kiseri::{QueryCreator, Result};

const HOUSES: [&str; 4] = ["Gryffindor", "Slytherin", "Hufflepuff", "Ravenclaw"];

pub async fn up(db: &QueryCreator) -> Result<()> {
    for name in HOUSES {
        db.insert_into("house")
            .values([("name", name.into())])
            .execute()
            .await?;
    }
    Ok(())
}

pub async fn down(db: &QueryCreator) -> Result<()> {
    db.delete_from("house").execute().await?;
    Ok(())
}
