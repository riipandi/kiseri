//! Transactions: a closure that commits on `Ok` and rolls back on `Err`, a rollback you can see,
//! and a transaction you end yourself, with a savepoint to undo part of it.
//!
//! Run it with `cargo run -p example-sqlite-transactions`.

use kiseri::{Error, Kiseri};
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

async fn vault(db: &Kiseri) -> kiseri::Result<Vec<String>> {
    let rows = db
        .select_from("deposit")
        .select(["owner"])
        .order_by("id")
        .execute()
        .await?;
    rows.iter().map(|row| row.get("owner")).collect()
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> kiseri::Result<()> {
    let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory()?));
    db.schema()
        .create_table("deposit")
        .add_column_with("id", "integer", |column| column.primary_key())
        .add_column_with("owner", "text", |column| column.not_null().unique())
        .execute()
        .await?;

    // `Ok` commits. Use `trx`, not `db`: on SQLite there is one connection, and the transaction
    // holds it, so `db` inside the closure would wait and then fail with `ConnectionBusy`.
    db.transaction()
        .execute(async |trx| {
            trx.insert_into("deposit")
                .values([("owner", "Harry Potter".into())])
                .execute_result()
                .await?;
            trx.insert_into("deposit")
                .values([("owner", "Hermione Granger".into())])
                .execute_result()
                .await?;
            // The closure's error type cannot be inferred from `Ok`, so name it.
            Ok::<_, Error>(())
        })
        .await?;
    println!("after commit: {:?}", vault(&db).await?);

    // The second insert breaks the unique constraint. The error rolls back the first one too.
    let result = db
        .transaction()
        .execute(async |trx| {
            trx.insert_into("deposit")
                .values([("owner", "Draco Malfoy".into())])
                .execute_result()
                .await?;
            trx.insert_into("deposit")
                .values([("owner", "Harry Potter".into())])
                .execute_result()
                .await?;
            Ok::<_, Error>(())
        })
        .await;
    match result {
        Err(Error::Database(error)) => println!("rolled back: {error}"),
        other => println!("unexpected: {other:?}"),
    }
    println!("after rollback: {:?}", vault(&db).await?);

    // A transaction you end yourself: a savepoint marks a point to return to.
    let trx = db.start_transaction().execute().await?;
    trx.insert_into("deposit")
        .values([("owner", "Luna Lovegood".into())])
        .execute_result()
        .await?;
    trx.savepoint("after_luna").await?;
    trx.insert_into("deposit")
        .values([("owner", "Cedric Diggory".into())])
        .execute_result()
        .await?;
    // Undo what came after the savepoint; Luna's deposit stays.
    trx.rollback_to_savepoint("after_luna").await?;
    trx.release_savepoint("after_luna").await?;
    trx.commit().await?;
    println!("after savepoint: {:?}", vault(&db).await?);

    // A transaction that is dropped before `commit` is rolled back.
    {
        let trx = db.start_transaction().execute().await?;
        trx.insert_into("deposit")
            .values([("owner", "Neville Longbottom".into())])
            .execute_result()
            .await?;
    }
    println!("after drop: {:?}", vault(&db).await?);

    // A finished transaction refuses more queries.
    let error = trx.select_from("deposit").select_all().execute().await.unwrap_err();
    println!("after commit, using it again: {error}");
    Ok(())
}
