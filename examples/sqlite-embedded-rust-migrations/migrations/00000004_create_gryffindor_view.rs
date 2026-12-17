//! Creates a view with a raw statement: the schema builders have no `create_view`, and a raw
//! expression runs as a whole statement through `execute`.

use kiseri::{QueryCreator, Result, sql};

pub async fn up(db: &QueryCreator) -> Result<()> {
    sql::raw(
        "create view gryffindor as \
         select wizard.first_name, wizard.last_name \
         from wizard inner join house on house.id = wizard.house_id \
         where house.name = 'Gryffindor'",
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn down(db: &QueryCreator) -> Result<()> {
    sql::raw("drop view gryffindor").execute(db).await?;
    Ok(())
}
