//! The first steps on Postgres: connect, then, inside one transaction, create a table, insert
//! rows, and select them into a struct. The transaction is rolled back at the end, so the
//! database is left as it was found.
//!
//! It reads the connection string from `DATABASE_URL`, and prints a line and exits when the
//! variable is not set. Run it with
//! `DATABASE_URL=postgres://kiseri:kiseri@localhost:5432/kiseri_test cargo run -p example-postgres-basic`.

use kiseri::{FromRow, Kiseri};
use kiseri_postgres::{PostgresDialect, PostgresDriver};

#[derive(FromRow)]
struct Wizard {
    id: i32,
    first_name: String,
    last_name: String,
    wand: Option<String>,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> kiseri::Result<()> {
    let Ok(url) = std::env::var("DATABASE_URL") else {
        println!("skipped: set DATABASE_URL to run this example against Postgres");
        return Ok(());
    };

    // `connect` builds a pool and opens connections as queries need them.
    let db = Kiseri::new(PostgresDialect::new(PostgresDriver::connect(&url)?));

    // Every statement below runs on one connection, and nothing is visible to other sessions until
    // `commit`.
    let trx = db.start_transaction().execute().await?;

    // A temporary table shadows any `wizard` table the database already has, and it goes away with
    // the transaction.
    trx.schema()
        .create_table("wizard")
        .temporary()
        .add_column_with("id", "serial", |column| column.primary_key())
        .add_column_with("first_name", "text", |column| column.not_null())
        .add_column_with("last_name", "text", |column| column.not_null())
        .add_column("wand", "text")
        .execute()
        .await?;

    // Every value is bound as a parameter ($1, $2, ...).
    trx.insert_into("wizard")
        .values([
            [
                ("first_name", "Harry".into()),
                ("last_name", "Potter".into()),
                ("wand", "Holly and phoenix".into()),
            ],
            [
                ("first_name", "Hermione".into()),
                ("last_name", "Granger".into()),
                ("wand", "Vine and dragon".into()),
            ],
            // No wand: the column stays null.
            [
                ("first_name", "Neville".into()),
                ("last_name", "Longbottom".into()),
                ("wand", kiseri::Value::Null),
            ],
        ])
        .execute()
        .await?;

    let query = trx
        .select_from("wizard")
        .select(["id", "first_name", "last_name", "wand"])
        .order_by("id");
    println!("sql: {}", query.compile()?.sql);

    // `execute_as` decodes each row into the struct; Postgres reports `serial` as `int4`, so `id` is `i32`.
    for wizard in query.execute_as::<Wizard>().await? {
        println!(
            "{}: {} {}, wand: {:?}",
            wizard.id, wizard.first_name, wizard.last_name, wizard.wand
        );
    }

    // Leave the database as it was found. `commit` would keep the table.
    trx.rollback().await?;
    Ok(())
}
